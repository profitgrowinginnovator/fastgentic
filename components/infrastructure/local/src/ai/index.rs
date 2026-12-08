use super::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::PathBuf,
};
const MAX_INDEX: u64 = 1024 * 1024;
#[derive(Serialize, Deserialize)]
struct Doc {
    version: u64,
    access: String,
    text: Option<String>,
    vector: Vec<f32>,
}
#[derive(Serialize, Deserialize)]
struct Index {
    tenant: String,
    embedding: String,
    docs: BTreeMap<String, Doc>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Op {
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
    },
}
fn key(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}
fn visible(ctx: &Context, d: &Doc) -> bool {
    d.text.is_some() && ctx.scopes.contains(&format!("document:{}", d.access))
}
fn citation(id: &str, d: &Doc) -> Value {
    json!({"id":id,"version":d.version,"text":d.text,"embedding":EMBEDDER_DIGEST})
}
fn terms(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}
fn search(
    ctx: &Context,
    docs: &BTreeMap<String, Doc>,
    query: &str,
    k: usize,
) -> Result<Value, ErrorCode> {
    if query.is_empty() || query.len() > 2048 || !(1..=4).contains(&k) {
        return Err(ErrorCode::InvalidInput);
    }
    let allowed: Vec<_> = docs.iter().filter(|(_, d)| visible(ctx, d)).collect();
    if allowed.is_empty() {
        return Ok(json!({"citations":[]}));
    }
    let q = embedding(ctx, query)?;
    let words = terms(query);
    let mut dense = Vec::new();
    let mut lexical = Vec::new();
    let corpus: Vec<_> = allowed
        .iter()
        .map(|(id, d)| terms(&format!("{} {}", id, d.text.as_deref().unwrap_or_default())))
        .collect();
    for ((id, d), vocab) in allowed.iter().zip(&corpus) {
        if d.vector.len() != q.len() {
            return Err(ErrorCode::Incompatible);
        }
        let similarity: f32 = q.iter().zip(&d.vector).map(|(a, b)| a * b).sum();
        let score: f32 = words
            .intersection(vocab)
            .map(|w| {
                (1.0 + corpus.len() as f32
                    / (1 + corpus.iter().filter(|d| d.contains(w)).count()) as f32)
                    .ln()
            })
            .sum();
        dense.push((*id, similarity));
        lexical.push((*id, score));
    }
    for ranking in [&mut dense, &mut lexical] {
        ranking.sort_by(|(a, x), (b, y)| y.total_cmp(x).then(a.cmp(b)));
    }
    let mut fused: BTreeMap<&String, f32> = BTreeMap::new();
    for ranking in [dense, lexical] {
        for (i, (id, _)) in ranking.into_iter().enumerate() {
            *fused.entry(id).or_default() += 1.0 / (61 + i) as f32;
        }
    }
    let mut order: Vec<_> = fused.into_iter().collect();
    order.sort_by(|(a, x), (b, y)| y.total_cmp(x).then(a.cmp(b)));
    Ok(
        json!({"citations":order.into_iter().take(k).map(|(id,_)|citation(id,&docs[id])).collect::<Vec<_>>()}),
    )
}
pub(super) fn run(ctx: &Context, input: &[u8]) -> Result<Value, ErrorCode> {
    scope(ctx, "fs:policy-index")?;
    let op: Op = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    scope(
        ctx,
        if matches!(op, Op::Upsert { .. } | Op::Delete { .. }) {
            "index:write"
        } else {
            "index:read"
        },
    )?;
    let path = PathBuf::from("/data").join(hex::encode(Sha256::digest(ctx.tenant.as_bytes())));
    let mut state: Index = match fs::File::open(&path) {
        Ok(f) => {
            let mut b = Vec::new();
            f.take(MAX_INDEX + 1)
                .read_to_end(&mut b)
                .map_err(|_| ErrorCode::Unavailable)?;
            if b.len() as u64 > MAX_INDEX {
                return Err(ErrorCode::Exhausted);
            }
            serde_json::from_slice(&b).map_err(|_| ErrorCode::Incompatible)?
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Index {
            tenant: ctx.tenant.clone(),
            embedding: EMBEDDER_DIGEST.into(),
            docs: Default::default(),
        },
        Err(_) => return Err(ErrorCode::Unavailable),
    };
    if state.tenant != ctx.tenant || state.embedding != EMBEDDER_DIGEST {
        return Err(ErrorCode::Incompatible);
    }
    let (id, expected, access, text) = match op {
        Op::Read { id, version } => {
            let d = state
                .docs
                .get(&id)
                .filter(|d| visible(ctx, d))
                .ok_or(ErrorCode::Denied)?;
            if d.version != version {
                return Err(ErrorCode::Conflict);
            }
            return Ok(json!({"citation":citation(&id,d)}));
        }
        Op::Search { query, k } => return search(ctx, &state.docs, &query, k),
        Op::Upsert {
            id,
            expected,
            access,
            text,
        } if key(&access) && !text.is_empty() && text.len() <= 768 => {
            (id, expected, access, Some(text))
        }
        Op::Delete { id, expected } if state.docs.get(&id).is_some_and(|d| d.text.is_some()) => {
            (id, expected, String::new(), None)
        }
        _ => return Err(ErrorCode::InvalidInput),
    };
    if !key(&id) {
        return Err(ErrorCode::InvalidInput);
    }
    if state.docs.get(&id).map_or(0, |d| d.version) != expected {
        return Err(ErrorCode::Conflict);
    }
    if !state.docs.contains_key(&id) && state.docs.len() >= 64 {
        return Err(ErrorCode::Exhausted);
    }
    let version = expected.checked_add(1).ok_or(ErrorCode::Exhausted)?;
    let vector = match &text {
        Some(t) => embedding(ctx, &format!("{id}: {t}"))?,
        None => vec![],
    };
    state.docs.insert(
        id.clone(),
        Doc {
            version,
            access,
            text,
            vector,
        },
    );
    let bytes = serde_json::to_vec(&state).map_err(|_| ErrorCode::Internal)?;
    if bytes.len() as u64 > MAX_INDEX {
        return Err(ErrorCode::Exhausted);
    }
    let tmp = path.with_extension("pending");
    let mut file = fs::File::create(&tmp).map_err(|_| ErrorCode::Unavailable)?;
    file.write_all(&bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| ErrorCode::Unavailable)?;
    fs::rename(tmp, path).map_err(|_| ErrorCode::Unavailable)?;
    Ok(json!({"id":id,"version":version}))
}
