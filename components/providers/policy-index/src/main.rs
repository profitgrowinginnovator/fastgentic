//! Versioned replacement for local.policy-index@1. Model calls use journaled
//! dispatch; the legacy Ollama index and its files remain unchanged.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use fastgentic_provider_contracts::{
    Scope,
    model::{EmbeddingIdentity, EmbeddingOperation, EmbeddingReply, EmbeddingRequest},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::Path,
};
mod source;
const MAX_INDEX: u64 = 1024 * 1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    schema_version: u32,
    actor: String,
    scope: Scope,
    profile: String,
    identity: EmbeddingIdentity,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Doc {
    version: u64,
    access: String,
    text: Option<String>,
    vector: Vec<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    locator: Option<source::Locator>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    schema_version: u32,
    scope: Scope,
    profile: String,
    identity: EmbeddingIdentity,
    docs: BTreeMap<String, Doc>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Op {
    Ingest {
        id: String,
        expected: u64,
        access: String,
        source: source::Source,
    },
    Upsert {
        id: String,
        expected: u64,
        access: String,
        text: String,
    },
    Delete {
        id: String,
        expected: u64,
    },
    Read {
        id: String,
        version: u64,
    },
    Search {
        query: String,
        k: usize,
        #[serde(default)]
        minimum_matches: usize,
    },
    Reindex {
        expected_embedding: String,
    },
}
fn require(ctx: &Context, permission: &str) -> Result<(), ErrorCode> {
    if ctx.scopes.iter().any(|value| value == permission) {
        Ok(())
    } else {
        Err(ErrorCode::Denied)
    }
}
fn key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}
fn read(path: &Path, limit: u64) -> Result<Vec<u8>, ErrorCode> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|_| ErrorCode::Unavailable)?;
    if bytes.len() as u64 > limit {
        return Err(ErrorCode::Exhausted);
    }
    Ok(bytes)
}
fn visible(ctx: &Context, doc: &Doc) -> bool {
    doc.text.is_some() && ctx.scopes.contains(&format!("document:{}", doc.access))
}
fn citation(id: &str, doc: &Doc, digest: &str) -> Value {
    let mut value = json!({"id":id,"version":doc.version,"text":doc.text,"embedding":digest});
    if let Some(locator) = &doc.locator {
        value["locator"] = json!(locator);
    }
    value
}
fn terms(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}
fn matches_text(doc: &Doc, words: &BTreeSet<String>, minimum: usize) -> bool {
    minimum == 0
        || doc
            .text
            .as_ref()
            .is_some_and(|text| terms(text).intersection(words).take(minimum).count() == minimum)
}
struct Lock;
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file("/data/writer.lock");
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoreRequest {
    phase: String,
    operation: Value,
    #[serde(default)]
    expected: Option<String>,
    #[serde(default)]
    replies: Vec<EmbeddingReply>,
}
fn vectors(
    binding: &Binding,
    inputs: Vec<String>,
    state: &Index,
    call: &StoreRequest,
) -> Result<Result<Vec<Vec<f32>>, Value>, ErrorCode> {
    if inputs.is_empty() {
        return Ok(Ok(Vec::new()));
    }
    let width = (32768 / binding.identity.settings.dimensions as usize).min(16);
    let requests: Vec<_> = inputs
        .chunks(width)
        .map(|batch| EmbeddingRequest {
            schema_version: 1,
            operation: EmbeddingOperation::Embed,
            profile: binding.profile.clone(),
            identity: binding.identity.clone(),
            inputs: batch.to_vec(),
        })
        .collect();
    let expected = hex::encode(Sha256::digest(
        serde_json::to_vec(&(state, &binding.identity)).map_err(|_| ErrorCode::Internal)?,
    ));
    if call.phase == "prepare" {
        return Ok(Err(
            json!({"kind":"embed","expected":expected,"requests":requests}),
        ));
    }
    if call.expected.as_deref() != Some(expected.as_str()) {
        return Err(ErrorCode::Conflict);
    }
    if requests.len() != call.replies.len() {
        return Err(ErrorCode::InvalidInput);
    }
    let mut result = Vec::new();
    for (request, reply) in requests.iter().zip(&call.replies) {
        reply
            .validate(&binding.scope, request)
            .map_err(|_| ErrorCode::Incompatible)?;
        match reply {
            EmbeddingReply::Completed { result: batch } => result.extend(batch.vectors.clone()),
            EmbeddingReply::ReindexRequired { expected, current } => {
                return Ok(Err(
                    json!({"status":"reindex-required","expected":expected,"current":current}),
                ));
            }
            EmbeddingReply::InvalidOutput { .. } => {
                return Err(ErrorCode::Incompatible);
            }
            EmbeddingReply::UnknownEffect { .. } => return Err(ErrorCode::UnknownEffect),
            EmbeddingReply::Rejected { code } => {
                return Err(match code {
                    fastgentic_provider_contracts::model::ModelError::Denied => ErrorCode::Denied,
                    _ => ErrorCode::Unavailable,
                });
            }
        }
    }
    Ok(Ok(result))
}
async fn run(ctx: &Context, input: &[u8]) -> Result<Value, ErrorCode> {
    if ctx.capability != "policy-index-store" {
        return Err(ErrorCode::Denied);
    }
    require(ctx, "fs:policy-index")?;
    if input.len() > 1024 * 1024 {
        return Err(ErrorCode::Exhausted);
    }
    let call: StoreRequest = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !matches!(call.phase.as_str(), "prepare" | "finish") {
        return Err(ErrorCode::InvalidInput);
    }
    let op: Op =
        serde_json::from_value(call.operation.clone()).map_err(|_| ErrorCode::InvalidInput)?;

    require(
        ctx,
        if matches!(
            op,
            Op::Ingest { .. } | Op::Upsert { .. } | Op::Delete { .. } | Op::Reindex { .. }
        ) {
            "index:write"
        } else {
            "index:read"
        },
    )?;
    let bytes = read(Path::new("/binding/config.json"), 16384)?;
    if let Ok(snapshot) = serde_json::from_slice::<source::Snapshot>(&bytes) {
        if call.phase != "prepare" || !call.replies.is_empty() || call.expected.is_some() {
            return Err(ErrorCode::InvalidInput);
        }
        return snapshot.read(ctx, op);
    }
    let binding: Binding = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Incompatible)?;
    if binding.schema_version != 1
        || binding.scope.validate().is_err()
        || binding.identity.validate().is_err()
        || fastgentic_provider_contracts::identifier(&binding.profile).is_err()
    {
        return Err(ErrorCode::Incompatible);
    }
    if binding.actor != ctx.actor || binding.scope.tenant != ctx.tenant {
        return Err(ErrorCode::Denied);
    }
    // A private directory per complete scope prevents application/environment sharing.
    let path = Path::new("/data").join(hex::encode(Sha256::digest(
        serde_json::to_vec(&binding.scope).map_err(|_| ErrorCode::Internal)?,
    )));
    let lock = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open("/data/writer.lock")
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                ErrorCode::Conflict
            } else {
                ErrorCode::Unavailable
            }
        })?;
    let _lock = Lock;
    drop(lock);
    let mut state: Index = match fs::metadata(&path) {
        Ok(_) => {
            serde_json::from_slice(&read(&path, MAX_INDEX)?).map_err(|_| ErrorCode::Incompatible)?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Index {
            schema_version: 1,
            scope: binding.scope.clone(),
            profile: binding.profile.clone(),
            identity: binding.identity.clone(),
            docs: BTreeMap::new(),
        },
        Err(_) => return Err(ErrorCode::Unavailable),
    };
    if state.schema_version != 1
        || state.scope != binding.scope
        || state.profile != binding.profile
        || state.identity.validate().is_err()
        || state.docs.len() > 64
    {
        return Err(ErrorCode::Incompatible);
    }
    let old_digest = state
        .identity
        .digest()
        .map_err(|_| ErrorCode::Incompatible)?;
    let digest = binding
        .identity
        .digest()
        .map_err(|_| ErrorCode::Incompatible)?;
    for (id, doc) in &state.docs {
        if !key(id)
            || !key(&doc.access) && doc.text.is_some()
            || doc
                .text
                .as_ref()
                .is_some_and(|text| text.is_empty() || text.len() > 768)
            || doc.text.is_some()
                && (doc.vector.len() != state.identity.settings.dimensions as usize
                    || doc.vector.iter().any(|value| !value.is_finite())
                    || (doc
                        .vector
                        .iter()
                        .map(|value| f64::from(*value).powi(2))
                        .sum::<f64>()
                        - 1.0)
                        .abs()
                        > 0.001)
        {
            return Err(ErrorCode::Incompatible);
        }
    }
    if state.identity != binding.identity && !matches!(op, Op::Reindex { .. }) {
        return Ok(
            json!({"status":"reindex-required","expected":state.identity,"current":binding.identity}),
        );
    }
    // Check all permissions and revisions before asking the stateless caller
    // for inference. Recheck them on finish against the current locked state.
    let mut locator = None;
    let op = match op {
        Op::Ingest {
            id,
            expected,
            access,
            source,
        } => {
            if !key(&id) || !key(&access) {
                return Err(ErrorCode::InvalidInput);
            }
            require(ctx, &format!("document:{access}"))?;
            let previous = state.docs.get(&id);
            if previous.is_some_and(|d| d.text.is_some() && !visible(ctx, d)) {
                return Err(ErrorCode::Denied);
            }
            if previous.map_or(0, |d| d.version) != expected {
                return Err(ErrorCode::Conflict);
            }
            let (text, location) = source.extract()?;
            if previous.is_some_and(|d| {
                d.locator.as_ref() == Some(&location)
                    && d.access == access
                    && d.text.as_ref() == Some(&text)
            }) {
                return Ok(json!({"status":"unchanged","id":id,"version":expected}));
            }
            locator = Some(location);
            Op::Upsert {
                id,
                expected,
                access,
                text,
            }
        }
        other => other,
    };
    let inputs = match &op {
        Op::Search {
            query,
            k,
            minimum_matches,
        } => {
            if query.trim().is_empty()
                || query.len() > 2048
                || !(1..=4).contains(k)
                || *minimum_matches > 16
            {
                return Err(ErrorCode::InvalidInput);
            }
            let words = terms(query);
            if state
                .docs
                .values()
                .any(|doc| visible(ctx, doc) && matches_text(doc, &words, *minimum_matches))
            {
                vec![query.clone()]
            } else {
                vec![]
            }
        }
        Op::Upsert {
            id,
            expected,
            access,
            text,
        } => {
            if !key(id) || !key(access) || text.trim().is_empty() || text.len() > 768 {
                return Err(ErrorCode::InvalidInput);
            }
            require(ctx, &format!("document:{access}"))?;
            if state
                .docs
                .get(id)
                .is_some_and(|doc| doc.text.is_some() && !visible(ctx, doc))
            {
                return Err(ErrorCode::Denied);
            }
            if state.docs.get(id).map_or(0, |doc| doc.version) != *expected {
                return Err(ErrorCode::Conflict);
            }
            if !state.docs.contains_key(id) && state.docs.len() >= 64 {
                return Err(ErrorCode::Exhausted);
            }
            expected.checked_add(1).ok_or(ErrorCode::Exhausted)?;
            vec![format!("{id}: {text}")]
        }
        Op::Reindex { expected_embedding } => {
            require(ctx, "index:reindex")?;
            if expected_embedding != &old_digest {
                return Err(ErrorCode::Conflict);
            }
            if state
                .docs
                .values()
                .any(|doc| doc.text.is_some() && !visible(ctx, doc))
            {
                return Err(ErrorCode::Denied);
            }
            if state.identity == binding.identity {
                vec![]
            } else {
                state
                    .docs
                    .iter()
                    .filter_map(|(id, doc)| doc.text.as_ref().map(|text| format!("{id}: {text}")))
                    .collect()
            }
        }
        _ => vec![],
    };
    if !inputs.is_empty() {
        require(ctx, "invoke:model")?;
        require(ctx, "model:embeddings")?;
        require(ctx, &format!("model:profile:{}", binding.profile))?;
    }
    let mut vectors = match vectors(&binding, inputs, &state, &call)? {
        Ok(vectors) => vectors.into_iter(),
        Err(plan) => return Ok(plan),
    };
    match op {
        Op::Ingest { .. } => return Err(ErrorCode::Internal),
        Op::Read { id, version } => {
            let doc = state
                .docs
                .get(&id)
                .filter(|doc| visible(ctx, doc))
                .ok_or(ErrorCode::Denied)?;
            if doc.version != version {
                return Err(ErrorCode::Conflict);
            }
            return Ok(json!({"citation":citation(&id,doc,&digest)}));
        }
        Op::Search {
            query,
            k,
            minimum_matches,
        } => {
            if query.trim().is_empty() || query.len() > 2048 || !(1..=4).contains(&k) {
                return Err(ErrorCode::InvalidInput);
            }
            let words = terms(&query);
            let allowed: Vec<_> = state
                .docs
                .iter()
                .filter(|(_, doc)| visible(ctx, doc) && matches_text(doc, &words, minimum_matches))
                .collect();
            if allowed.is_empty() {
                return Ok(if minimum_matches > 0 {
                    json!({"status":"no-evidence","citations":[]})
                } else {
                    json!({"citations":[]})
                });
            }
            let q = vectors.next().ok_or(ErrorCode::Incompatible)?;

            let mut dense = Vec::new();
            let mut lexical = Vec::new();
            let corpus: Vec<_> = allowed
                .iter()
                .map(|(id, doc)| {
                    terms(&format!(
                        "{} {}",
                        id,
                        doc.text.as_deref().unwrap_or_default()
                    ))
                })
                .collect();
            for ((id, doc), vocab) in allowed.iter().zip(&corpus) {
                let similarity: f32 = q.iter().zip(&doc.vector).map(|(a, b)| a * b).sum();
                let score: f32 = words
                    .intersection(vocab)
                    .map(|word| {
                        (1.0 + corpus.len() as f32
                            / (1 + corpus.iter().filter(|doc| doc.contains(word)).count()) as f32)
                            .ln()
                    })
                    .sum();
                dense.push((*id, similarity));
                lexical.push((*id, score));
            }
            let mut fused: BTreeMap<&String, f32> = BTreeMap::new();
            for mut ranking in [dense, lexical] {
                ranking.sort_by(|(a, x), (b, y)| y.total_cmp(x).then(a.cmp(b)));
                for (i, (id, _)) in ranking.into_iter().enumerate() {
                    *fused.entry(id).or_default() += 1.0 / (61 + i) as f32;
                }
            }
            let mut order: Vec<_> = fused.into_iter().collect();
            order.sort_by(|(a, x), (b, y)| y.total_cmp(x).then(a.cmp(b)));
            return Ok(
                json!({"citations":order.into_iter().take(k).map(|(id,_)|citation(id,&state.docs[id],&digest)).collect::<Vec<_>>()}),
            );
        }
        Op::Reindex { expected_embedding } => {
            require(ctx, "index:reindex")?;
            if expected_embedding != old_digest {
                return Err(ErrorCode::Conflict);
            }
            if state.identity == binding.identity {
                return Ok(json!({"status":"unchanged","embedding":digest}));
            }
            if state
                .docs
                .values()
                .any(|doc| doc.text.is_some() && !visible(ctx, doc))
            {
                return Err(ErrorCode::Denied);
            }
            for doc in state.docs.values_mut() {
                if doc.text.is_some() {
                    doc.vector = vectors.next().ok_or(ErrorCode::Incompatible)?;
                }
            }
            state.identity = binding.identity.clone();
        }
        Op::Upsert {
            id,
            expected,
            access,
            text,
        } => {
            if !key(&id) || !key(&access) || text.trim().is_empty() || text.len() > 768 {
                return Err(ErrorCode::InvalidInput);
            }
            require(ctx, &format!("document:{access}"))?;
            if state
                .docs
                .get(&id)
                .is_some_and(|doc| doc.text.is_some() && !visible(ctx, doc))
            {
                return Err(ErrorCode::Denied);
            }
            if state.docs.get(&id).map_or(0, |doc| doc.version) != expected {
                return Err(ErrorCode::Conflict);
            }
            if !state.docs.contains_key(&id) && state.docs.len() >= 64 {
                return Err(ErrorCode::Exhausted);
            }
            let version = expected.checked_add(1).ok_or(ErrorCode::Exhausted)?;
            let vector = vectors.next().ok_or(ErrorCode::Incompatible)?;
            state.docs.insert(
                id.clone(),
                Doc {
                    version,
                    access,
                    text: Some(text),
                    locator,
                    vector,
                },
            );
            save(&path, &state)?;
            return Ok(json!({"id":id,"version":version}));
        }
        Op::Delete { id, expected } => {
            let doc = state
                .docs
                .get_mut(&id)
                .filter(|doc| visible(ctx, doc))
                .ok_or(ErrorCode::Denied)?;
            if doc.version != expected {
                return Err(ErrorCode::Conflict);
            }
            doc.version = expected.checked_add(1).ok_or(ErrorCode::Exhausted)?;
            doc.text = None;
            doc.locator = None;
            doc.vector.clear();
            let version = doc.version;
            save(&path, &state)?;
            return Ok(json!({"id":id,"version":version}));
        }
    }
    save(&path, &state)?;
    Ok(json!({"status":"reindexed","embedding":digest}))
}
fn save(path: &Path, state: &Index) -> Result<(), ErrorCode> {
    let bytes = serde_json::to_vec(state).map_err(|_| ErrorCode::Internal)?;
    if bytes.len() as u64 > MAX_INDEX {
        return Err(ErrorCode::Exhausted);
    }
    let pending = path.with_extension("pending");
    let mut file = fs::File::create(&pending).map_err(|_| ErrorCode::Unavailable)?;
    file.write_all(&bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| ErrorCode::UnknownEffect)?;
    fs::rename(pending, path).map_err(|_| ErrorCode::UnknownEffect)
}
struct PolicyIndex;
impl exports::fastgentic::runtime::application::Guest for PolicyIndex {
    fn describe() -> Vec<u8> {
        br#"{"provider":"scoped-policy-index","contract":"local.policy-index-store@1","schema_version":1,"operations":["ingest","upsert","delete","read","search","reindex"]}"#.to_vec()
    }
    fn export_definition() -> Vec<u8> {
        Self::describe()
    }
    async fn step(ctx: Context, input: Vec<u8>, _: Option<Vec<u8>>) -> StepResult {
        match run(&ctx, &input).await {
            Ok(value) => StepResult::Completed(
                if value["kind"] == "embed" {
                    value
                } else {
                    json!({"kind":"done","output":value})
                }
                .to_string()
                .into_bytes(),
            ),

            Err(ErrorCode::UnknownEffect) => StepResult::Failed(Failure {
                code: ErrorCode::UnknownEffect,
                retryable: false,
            }),
            Err(code) => StepResult::Completed(
                json!({"kind":"rejected","code":match code {
                    ErrorCode::InvalidInput=>"invalid-input",ErrorCode::Denied=>"denied",
                    ErrorCode::Unavailable=>"unavailable",ErrorCode::Conflict=>"conflict",
                    ErrorCode::Timeout=>"timeout",ErrorCode::UnknownEffect=>"unknown-effect",
                    ErrorCode::Incompatible=>"incompatible",ErrorCode::Internal=>"internal",
                    ErrorCode::Cancelled=>"cancelled",ErrorCode::Exhausted=>"exhausted",
                }})
                .to_string()
                .into_bytes(),
            ),
        }
    }
}
export!(PolicyIndex);
fn main() {}
