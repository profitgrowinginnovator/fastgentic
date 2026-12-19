//! Bounded PMD rendering with deployment-scoped input and output mounts.
wit_bindgen::generate!({path:"../../../wit/runtime",world:"application-component"});

use base64::{Engine, engine::general_purpose::STANDARD};
use fastgentic::runtime::types::{Context, ErrorCode, Failure, StepResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

const MAX_SOURCE: usize = 256 * 1024;
const MAX_ASSET: usize = 4 * 1024 * 1024;
const MAX_PAGES: usize = 24;
const MAX_RECEIPT: usize = 8192;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    pmd_sha256: String,
    byte_count: usize,
    #[serde(default)]
    recover: bool,
    #[serde(default)]
    record_manifest: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    format: String,
    page: usize,
    digest: String,
    bytes: usize,
}

fn hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn bounded_read(path: &Path, limit: usize) -> Result<Vec<u8>, ErrorCode> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| ErrorCode::Unavailable)?;
    if bytes.len() > limit {
        return Err(ErrorCode::Exhausted);
    }
    Ok(bytes)
}

fn install(root: &Path, attempt: &str, digest: &str, bytes: &[u8]) -> io::Result<()> {
    let draft = root.join(format!(".{digest}.{attempt}.partial"));
    let mut file = File::options().create_new(true).write(true).open(&draft)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::hard_link(&draft, root.join(digest)));
    let cleanup = fs::remove_file(&draft);
    result.and(cleanup)
}

fn verify(root: &Path, name: &str, size: usize, digest: &str) -> Result<Vec<u8>, ErrorCode> {
    let path = root.join(name);
    if !fs::symlink_metadata(&path)
        .map_err(|_| ErrorCode::Unavailable)?
        .is_file()
    {
        return Err(ErrorCode::Conflict);
    }
    let bytes = bounded_read(&path, size)?;
    if bytes.len() != size || hash(&bytes) != digest {
        return Err(ErrorCode::Conflict);
    }
    Ok(bytes)
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn install_verified(root: &Path, attempt: &str, name: &str, bytes: &[u8]) -> Result<(), ErrorCode> {
    if let Err(error) = install(root, attempt, name, bytes) {
        if error.kind() != io::ErrorKind::AlreadyExists {
            return Err(ErrorCode::Unavailable);
        }
        verify(root, name, bytes.len(), &hash(bytes))?;
    }
    Ok(())
}

fn store(
    root: &Path,
    attempt: &str,
    format: &'static str,
    page: usize,
    bytes: &[u8],
) -> Result<Asset, ErrorCode> {
    if bytes.is_empty() || bytes.len() > MAX_ASSET {
        return Err(ErrorCode::Exhausted);
    }
    let digest = hash(bytes);
    install_verified(root, attempt, &digest, bytes)?;
    Ok(Asset {
        format: format.into(),
        page,
        digest,
        bytes: bytes.len(),
    })
}

fn recover(root: &Path, receipt: &str, req: &Request) -> Result<Vec<u8>, ErrorCode> {
    let path = root.join(receipt);
    if !fs::symlink_metadata(&path)
        .map_err(|_| ErrorCode::Unavailable)?
        .is_file()
    {
        return Err(ErrorCode::Conflict);
    }
    let bytes = bounded_read(&path, MAX_RECEIPT)?;
    let assets: Vec<Asset> = serde_json::from_slice(&bytes).map_err(|_| ErrorCode::Conflict)?;
    if !(4..=MAX_PAGES + 3).contains(&assets.len()) {
        return Err(ErrorCode::Conflict);
    }
    let [source, pdf, pages @ .., html] = assets.as_slice() else {
        return Err(ErrorCode::Conflict);
    };
    if source.format != "pmd"
        || source.page != 0
        || source.digest != req.pmd_sha256
        || source.bytes != req.byte_count
        || pdf.format != "pdf"
        || pdf.page != 0
        || html.format != "html"
        || html.page != 0
        || pages
            .iter()
            .enumerate()
            .any(|(index, page)| page.format != "page" || page.page != index + 1)
    {
        return Err(ErrorCode::Conflict);
    }
    for asset in assets {
        if !valid_digest(&asset.digest) || !(1..=MAX_ASSET).contains(&asset.bytes) {
            return Err(ErrorCode::Conflict);
        }
        verify(root, &asset.digest, asset.bytes, &asset.digest)?;
    }
    Ok(bytes)
}

fn render(ctx: &Context, input: &[u8]) -> Result<Vec<u8>, ErrorCode> {
    if ctx.capability != "pmd-render"
        || !["fs:pmd-input", "fs:pmd-output"]
            .iter()
            .all(|grant| ctx.scopes.iter().any(|scope| scope == grant))
    {
        return Err(ErrorCode::Denied);
    }
    let req: Request = serde_json::from_slice(input).map_err(|_| ErrorCode::InvalidInput)?;
    if !valid_digest(&req.pmd_sha256) || !(1..=MAX_SOURCE).contains(&req.byte_count) {
        return Err(ErrorCode::InvalidInput);
    }
    let root = Path::new("/output");
    let binding = serde_json::to_vec(&(
        "pmd-render-v1",
        &ctx.tenant,
        &ctx.actor,
        &req.pmd_sha256,
        req.byte_count,
    ))
    .map_err(|_| ErrorCode::Internal)?;
    let receipt = format!("receipt-{}", hash(&binding));
    if req.recover {
        return reply(recover(root, &receipt, &req)?, req.record_manifest);
    }
    let source = Path::new("/input").join(&req.pmd_sha256);
    if !fs::symlink_metadata(&source)
        .map_err(|_| ErrorCode::Unavailable)?
        .is_file()
    {
        return Err(ErrorCode::InvalidInput);
    }
    let bytes = bounded_read(&source, req.byte_count)?;
    if bytes.len() != req.byte_count || hash(&bytes) != req.pmd_sha256 {
        return Err(ErrorCode::Conflict);
    }
    let document =
        pmd_parser::parse(std::str::from_utf8(&bytes).map_err(|_| ErrorCode::InvalidInput)?)
            .map_err(|_| ErrorCode::InvalidInput)?;
    if !pmd_parser::check(&document).is_empty() {
        return Err(ErrorCode::InvalidInput);
    }
    let layout = pmd_layout::layout(&document).map_err(|_| ErrorCode::InvalidInput)?;
    let layout = match &document.layout {
        Some(section) => {
            layout
                .confirm(section)
                .map_err(|_| ErrorCode::InvalidInput)?;
            pmd_layout::paint(&document).map_err(|_| ErrorCode::InvalidInput)?
        }
        None => layout,
    };
    if !(1..=MAX_PAGES).contains(&layout.pages.len()) {
        return Err(ErrorCode::Exhausted);
    }
    let attempt = hash(format!("{}:{}", ctx.execution, ctx.trace).as_bytes());
    let mut assets = vec![store(root, &attempt, "pmd", 0, &bytes)?];
    let pdf = layout.pdf(&document).map_err(|_| ErrorCode::InvalidInput)?;
    assets.push(store(root, &attempt, "pdf", 0, &pdf)?);
    let mut html = String::from(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Printable document</title>",
    );
    for index in 0..layout.pages.len() {
        let svg = layout.page_svg(index);
        if html.len() + svg.len().div_ceil(3) * 4 + 128 > MAX_ASSET {
            return Err(ErrorCode::Exhausted);
        }
        assets.push(store(root, &attempt, "page", index + 1, svg.as_bytes())?);
        html.push_str(&format!(
            "<img alt=\"Page {}\" src=\"data:image/svg+xml;base64,{}\">",
            index + 1,
            STANDARD.encode(svg)
        ));
    }
    html.push_str("</html>");
    assets.push(store(root, &attempt, "html", 0, html.as_bytes())?);
    let manifest = serde_json::to_vec(&assets).map_err(|_| ErrorCode::Internal)?;
    if manifest.len() > MAX_RECEIPT {
        return Err(ErrorCode::Exhausted);
    }
    install_verified(root, &attempt, &receipt, &manifest)?;
    reply(manifest, req.record_manifest)
}

fn reply(manifest: Vec<u8>, record_manifest: bool) -> Result<Vec<u8>, ErrorCode> {
    if !record_manifest {
        return Ok(manifest);
    }
    let artifacts = String::from_utf8(manifest).map_err(|_| ErrorCode::Internal)?;
    serde_json::to_vec(&serde_json::json!({"artifacts":artifacts})).map_err(|_| ErrorCode::Internal)
}

struct Provider;
impl exports::fastgentic::runtime::application::Guest for Provider {
    fn describe() -> Vec<u8> {
        br#"{"provider":"pmd-render","schema_version":1}"#.to_vec()
    }

    fn export_definition() -> Vec<u8> {
        Self::describe()
    }

    async fn step(ctx: Context, input: Vec<u8>, checkpoint: Option<Vec<u8>>) -> StepResult {
        let result = if checkpoint.is_some() {
            Err(ErrorCode::InvalidInput)
        } else {
            render(&ctx, &input)
        };
        match result {
            Ok(receipt) => StepResult::Completed(receipt),
            Err(code) => StepResult::Failed(Failure {
                code,
                retryable: false,
            }),
        }
    }
}

export!(Provider);
fn main() {}
