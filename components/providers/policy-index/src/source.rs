//! A source is one bounded extract from an immutable document held by the caller.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub mime: String,
    pub content_base64: String,
    pub page: Option<u32>,
    pub pointer: Option<String>,
    #[serde(default)]
    pub start: usize,
    pub end: Option<usize>,
}

#[derive(Deserialize, Serialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Locator {
    pub mime: String,
    pub sha256: String,
    pub page: Option<u32>,
    pub pointer: Option<String>,
    pub start: usize,
    pub end: usize,
}

impl Source {
    pub fn extract(self) -> Result<(String, Locator), ErrorCode> {
        let invalid = ErrorCode::InvalidInput;
        if self.content_base64.len() > 12288 {
            return Err(ErrorCode::Exhausted);
        }
        let bytes = STANDARD.decode(self.content_base64).map_err(|_| invalid)?;
        let text = match (self.mime.as_str(), self.page, self.pointer.as_deref()) {
            ("text/plain" | "text/markdown", None, None) => {
                std::str::from_utf8(&bytes).map_err(|_| invalid)?.to_owned()
            }
            ("application/json", None, Some(path))
                if path.starts_with('/') && path.len() <= 128 =>
            {
                let data: Value = serde_json::from_slice(&bytes).map_err(|_| invalid)?;
                data.pointer(path)
                    .and_then(Value::as_str)
                    .ok_or(invalid)?
                    .to_owned()
            }
            ("application/pdf", Some(page @ 1..=32), None) if bytes.starts_with(b"%PDF-") => {
                let pdf = lopdf::Document::load_mem_with_options(
                    &bytes,
                    lopdf::LoadOptions {
                        strict: true,
                        max_decompressed_size: Some(65536),
                        ..Default::default()
                    },
                )
                .map_err(|_| invalid)?;
                if pdf.is_encrypted()
                    || pdf.objects.len() > 256
                    || !pdf.get_pages().contains_key(&page)
                {
                    return Err(invalid);
                }
                pdf.extract_text_with_limit(&[page], 65536)
                    .map_err(|_| invalid)?
            }
            _ => return Err(invalid),
        };
        let end = self.end.unwrap_or(text.len());
        let chunk = text
            .get(self.start..end)
            .filter(|s| !s.trim().is_empty() && s.len() <= 768)
            .ok_or(invalid)?;
        Ok((
            chunk.to_owned(),
            Locator {
                mime: self.mime,
                sha256: hex::encode(Sha256::digest(bytes)),
                page: self.page,
                pointer: self.pointer,
                start: self.start,
                end,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source(mime: &str, bytes: &[u8]) -> Source {
        Source {
            mime: mime.into(),
            content_base64: STANDARD.encode(bytes),
            page: None,
            pointer: None,
            start: 0,
            end: None,
        }
    }
    #[test]
    fn exact_offsets_are_utf8_byte_ranges() {
        let mut s = source("text/plain", "£25 claim".as_bytes());
        s.start = 1;
        assert!(s.extract().is_err());
        let mut s = source("text/plain", "£25 claim".as_bytes());
        s.start = 5;
        let (text, loc) = s.extract().unwrap();
        assert_eq!(text, "claim");
        assert_eq!((loc.start, loc.end), (5, 10));
    }
    #[test]
    fn structured_source_selects_only_the_requested_string() {
        let mut s = source(
            "application/json",
            br#"{"terms":["one","two"],"other":"do not disclose"}"#,
        );
        s.pointer = Some("/terms/1".into());
        let (text, loc) = s.extract().unwrap();
        assert_eq!(text, "two");
        assert_eq!(loc.pointer.as_deref(), Some("/terms/1"));
        assert!(source("application/json", b"{}").extract().is_err());
        assert!(source("application/pdf", b"%PDF-").extract().is_err());
        assert!(source("text/plain", &[b'a'; 769]).extract().is_err());
    }
    #[test]
    fn exact_pdf_page() {
        use lopdf::{Document, Stream, dictionary};
        let mut pdf = Document::with_version("1.5");
        let pages = pdf.new_object_id();
        let font =
            pdf.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
        let content = pdf.add_object(Stream::new(
            dictionary! {},
            b"BT /F1 12 Tf 20 40 Td (Refund window) Tj ET".to_vec(),
        ));
        let page=pdf.add_object(dictionary!{"Type"=>"Page","Parent"=>pages,"Resources"=>dictionary!{"Font"=>dictionary!{"F1"=>font}},"Contents"=>content,"MediaBox"=>vec![0.into(),0.into(),300.into(),300.into()]});
        pdf.objects.insert(
            pages,
            dictionary! {"Type"=>"Pages","Kids"=>vec![page.into()],"Count"=>1}.into(),
        );
        let root = pdf.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
        pdf.trailer.set("Root", root);
        let mut bytes = Vec::new();
        pdf.save_to(&mut bytes).unwrap();
        let mut s = source("application/pdf", &bytes);
        s.page = Some(1);
        let (text, loc) = s.extract().unwrap();
        assert_eq!(text.trim(), "Refund window");
        assert_eq!(loc.page, Some(1));
        let mut missing = source("application/pdf", &bytes);
        missing.page = Some(2);
        assert!(missing.extract().is_err());
    }
}

// A custodian can mount immutable, content-addressed extracts for exact reads.
// The logical name, expected hash and version come from the caller's authorized
// record. This path has no writable filesystem, search or model capability.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub schema_version: u32,
    pub tenant: String,
    pub actors: BTreeSet<String>,
    pub access: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    version: u64,
    source: Source,
}

impl Snapshot {
    pub fn read(self, ctx: &Context, op: Op) -> Result<Value, ErrorCode> {
        if self.schema_version != 1
            || self.tenant != ctx.tenant
            || !self.actors.contains(&ctx.actor)
            || !key(&self.access)
        {
            return Err(ErrorCode::Denied);
        }
        require(ctx, &format!("document:{}", self.access))?;
        let Op::Read { id, version } = op else {
            return Err(ErrorCode::Denied);
        };
        if version == 0
            || id.len() != 64
            || !id
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err(ErrorCode::InvalidInput);
        }
        let path = Path::new("/binding").join(format!("{id}-{version}.json"));
        let entry: Entry =
            serde_json::from_slice(&read(&path, 16384)?).map_err(|_| ErrorCode::Incompatible)?;
        if entry.version != version {
            return Err(ErrorCode::Conflict);
        }
        let (text, locator) = entry.source.extract()?;
        if locator.sha256 != id {
            return Err(ErrorCode::Incompatible);
        }
        Ok(json!({"citation":{"id":id,"version":version,"text":text,"locator":locator}}))
    }
}
