//! Build-side scanning only. The pure Rust syntax parser is not a Python runtime
//! and this maintainer executable is never shipped in a public CLI payload.
use super::*;
use flate2::read::GzDecoder;
use ruff_python_ast::token::TokenKind;
use ruff_python_parser::parse_module;
use std::io::{Cursor, Seek, SeekFrom};
const MEMBER: u64 = 512 << 20;
const EXPANDED: u64 = 2 << 30;
const ABI: [&[u8]; 4] = [
    b"Py_Initialize\0",
    b"Py_Main\0",
    b"PyRun_SimpleString\0",
    b"Py_InitializeFromConfig\0",
];

fn python_name(name: &str) -> bool {
    let name = name
        .strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".dll"))
        .unwrap_or(name);
    name == "python"
        || name == "pythonw"
        || name.strip_prefix("python").is_some_and(|suffix| {
            !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        })
}
fn path(name: &str) -> Result<()> {
    let name = name.replace('\\', "/").to_ascii_lowercase();
    if name.split('/').any(|part| {
        python_name(part)
            || part.starts_with("libpython")
            || part.starts_with("pypy")
            || matches!(part, "site-packages" | "dist-packages" | "__pycache__")
    }) || [".py", ".pyc", ".pyo", ".pyw", ".whl", ".pyd", ".pyz"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
    {
        return Err(format!("Python package or file: {name}").into());
    }
    Ok(())
}
fn syntax(bytes: &[u8]) -> bool {
    if bytes.len() > 1 << 20 || bytes.contains(&0) {
        return false;
    }
    let source = String::from_utf8_lossy(bytes);
    if let Ok(parsed) = parse_module(&source) {
        return parsed.tokens().iter().any(|token| {
            matches!(
                token.kind(),
                TokenKind::Import | TokenKind::Def | TokenKind::Class
            )
        });
    }
    // Isolate import statements when a newer Python construct prevents the
    // pinned parser from parsing the whole file. JavaScript imports do not parse
    // as Python statements. Def/class headers are conservatively rejected too.
    source.lines().flat_map(|line| line.split(';')).any(|line| {
        let line = line.trim();
        if line.starts_with("import ") || line.starts_with("from ") {
            return line.contains('\u{fffd}') || parse_module(line).is_ok();
        }
        if line
            .char_indices()
            .filter(|(_, c)| *c == ':')
            .any(|(i, _)| {
                let rest = line[i + 1..].trim_start();
                (rest.starts_with("import ") || rest.starts_with("from "))
                    && (rest.contains('\u{fffd}') || parse_module(rest).is_ok())
            })
        {
            return true;
        }
        let line = line.strip_prefix("async ").unwrap_or(line);
        (line.starts_with("def ") && line.contains('('))
            || (line.starts_with("class ")
                && (line.ends_with(':') || (line.contains('(') && !line.contains('{'))))
    })
}
fn bounded(mut source: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    source.by_ref().take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err("oversized payload member".into());
    }
    Ok(bytes)
}
#[derive(Default)]
struct Inspector {
    expanded: u64,
}
impl Inspector {
    fn member(&mut self, name: &str, bytes: &[u8], depth: usize) -> Result<()> {
        path(name)?;
        self.expanded = self
            .expanded
            .checked_add(bytes.len() as u64)
            .ok_or("inspection budget overflow")?;
        if self.expanded > EXPANDED {
            return Err("payload expanded-byte budget exceeded".into());
        }
        if bytes.len() >= 16
            && &bytes[2..4] == b"\r\n"
            && (3300..4000).contains(&u16::from_le_bytes([bytes[0], bytes[1]]))
            && matches!(u32::from_le_bytes(bytes[4..8].try_into()?), 0 | 1 | 3)
        {
            return Err(format!("Python bytecode header: {name}").into());
        }
        let shebang = bytes.starts_with(b"#!")
            && String::from_utf8_lossy(&bytes[..bytes.len().min(256)])
                .to_ascii_lowercase()
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '_')
                .any(|word| {
                    python_name(word)
                        || word.strip_prefix("pypy").is_some_and(|suffix| {
                            suffix.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                        })
                });
        if shebang
            || ABI
                .iter()
                .any(|marker| memchr::memmem::find(bytes, marker).is_some())
        {
            return Err(format!("Python executable content: {name}").into());
        }
        if syntax(bytes) {
            return Err(format!("Python source content: {name}").into());
        }
        let zip = bytes.starts_with(b"PK\x03\x04");
        let gzip = bytes.starts_with(b"\x1f\x8b");
        let tar = bytes.get(257..262) == Some(b"ustar".as_slice());
        if zip || gzip || tar {
            if depth >= 6 {
                return Err("nested archive exceeds inspection depth".into());
            }
            if zip {
                let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
                for i in 0..archive.len() {
                    let mut entry = archive.by_index(i)?;
                    if entry.size() > MEMBER {
                        return Err("oversized nested member".into());
                    }
                    let name = entry.name()?.into_owned();
                    let content = bounded(&mut entry, MEMBER)?;
                    self.member(&name, &content, depth + 1)?;
                }
            } else if gzip {
                let content = bounded(GzDecoder::new(bytes), MEMBER)?;
                self.member(
                    &format!("{}.unpacked", name.strip_suffix(".gz").unwrap_or(name)),
                    &content,
                    depth + 1,
                )?;
            } else {
                self.archive(Cursor::new(bytes), depth + 1)?;
            }
        }
        Ok(())
    }
    fn archive(&mut self, source: impl Read, depth: usize) -> Result<()> {
        for entry in tar::Archive::new(source).entries()? {
            let mut entry = entry?;
            if entry.size() > MEMBER {
                return Err("oversized archive member".into());
            }
            let name = entry.path()?.to_string_lossy().into_owned();
            if let Some(link) = entry.link_name()? {
                path(&link.to_string_lossy())?;
            }
            let bytes = if entry.header().entry_type().is_file() {
                bounded(&mut entry, MEMBER)?
            } else {
                Vec::new()
            };
            self.member(&name, &bytes, depth)?;
        }
        Ok(())
    }
    fn image(&mut self, source: impl Read) -> Result<()> {
        let spool = tempfile::tempdir()?;
        let mut entries = BTreeMap::new();
        let mut total = 0_u64;
        for entry in tar::Archive::new(source).entries()? {
            let entry = entry?;
            let name = entry.path()?.to_string_lossy().into_owned();
            if !entry.header().entry_type().is_file() {
                continue;
            }
            if entries.contains_key(&name) {
                return Err("duplicate image archive path".into());
            }
            if entry.size() > MEMBER {
                return Err("oversized image member".into());
            }
            total = total
                .checked_add(entry.size())
                .ok_or("image size overflow")?;
            if total > EXPANDED {
                return Err("image archive byte budget exceeded".into());
            }
            // Opaque spool names avoid archive-path extraction and retain one
            // filesystem layer at a time instead of loading an entire image.
            let file = spool.path().join(entries.len().to_string());
            let count = io::copy(&mut entry.take(MEMBER + 1), &mut fs::File::create(&file)?)?;
            if count > MEMBER {
                return Err("oversized image member".into());
            }
            entries.insert(name, file);
        }
        let manifest: Value = serde_json::from_slice(&bounded(
            fs::File::open(
                entries
                    .get("manifest.json")
                    .ok_or("missing image manifest")?,
            )?,
            1 << 20,
        )?)?;
        let manifest = manifest
            .as_array()
            .filter(|items| !items.is_empty())
            .ok_or("empty image archive")?;
        for item in manifest {
            let config: Value = serde_json::from_slice(&bounded(
                fs::File::open(
                    entries
                        .get(item["Config"].as_str().ok_or("invalid image config path")?)
                        .ok_or("missing image config")?,
                )?,
                1 << 20,
            )?)?;
            let config = config
                .get("config")
                .and_then(Value::as_object)
                .ok_or("invalid image runtime config")?;
            for key in ["Entrypoint", "Cmd"] {
                let value = config.get(key).unwrap_or(&Value::Null);
                if !value.is_null() && !value.is_array() {
                    return Err("invalid image command".into());
                }
                if let Some(args) = value.as_array() {
                    for arg in args {
                        let arg = arg
                            .as_str()
                            .ok_or("invalid image command")?
                            .to_ascii_lowercase();
                        if arg
                            .split(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '_')
                            .any(|word| {
                                python_name(word)
                                    || word.strip_prefix("pypy").is_some_and(|s| {
                                        s.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                                    })
                            })
                        {
                            return Err("Python image command".into());
                        }
                    }
                }
            }
            let layers = item["Layers"]
                .as_array()
                .filter(|layers| !layers.is_empty())
                .ok_or("image contains no filesystem layers")?;
            for layer in layers {
                let file = entries
                    .get(layer.as_str().ok_or("invalid layer name")?)
                    .ok_or("missing image layer")?;
                let mut file = fs::File::open(file)?;
                let mut magic = [0; 2];
                file.read_exact(&mut magic)?;
                file.seek(SeekFrom::Start(0))?;
                if magic == [0x1f, 0x8b] {
                    self.archive(GzDecoder::new(file), 0)?;
                } else {
                    self.archive(file, 0)?;
                }
            }
        }
        Ok(())
    }
}
pub(super) fn inspect(mode: &str, file: &Path, embedded: Option<&Path>) -> Result<()> {
    let mut input = fs::File::open(file)?;
    if input.metadata()?.len() > MEMBER {
        return Err("oversized payload archive".into());
    }
    if let Some(asset) = embedded {
        let bytes = bounded(&mut input, MEMBER)?;
        let asset = bounded(fs::File::open(asset)?, MEMBER)?;
        if bytes.is_empty() || memchr::memmem::find(&asset, &bytes).is_none() {
            return Err("native installer differs from the inspected release payload".into());
        }
        input.seek(SeekFrom::Start(0))?;
    }
    let mut inspector = Inspector::default();
    match mode {
        "archive" => {
            let mut magic = [0; 2];
            input.read_exact(&mut magic)?;
            input.seek(SeekFrom::Start(0))?;
            if magic == [0x1f, 0x8b] {
                inspector.archive(GzDecoder::new(input), 0)?;
            } else {
                inspector.archive(input, 0)?;
            }
        }
        "image" => {
            let mut magic = [0; 2];
            input.read_exact(&mut magic)?;
            input.seek(SeekFrom::Start(0))?;
            if magic == [0x1f, 0x8b] {
                inspector.image(GzDecoder::new(input))?;
            } else {
                inspector.image(input)?;
            }
        }
        _ => return Err("unsupported payload inspection mode".into()),
    }
    println!(
        "{}",
        json!({"stage":"payload-inspection","mode":mode,"passed":true,"expanded_bytes":inspector.expanded})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tar(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut archive = tar::Builder::new(Vec::new());
        for (name, bytes) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            archive.append_data(&mut header, name, *bytes).unwrap();
        }
        archive.into_inner().unwrap()
    }
    #[test]
    fn rejects_renamed_source_executables_and_bytecode() {
        for data in [
            b"#!/usr/bin/env python3\n".as_slice(),
            b"import os\n",
            b"ELF\0Py_InitializeFromConfig\0",
            b"def run():\n    return 1\n",
            b"type Alias[T = int] = T\nimport os\n",
            b"def f[T = int]():\n    return 1\n",
            b"type Alias[T = int] = T\nif True: import os\n",
            b"# coding: latin-1\nimport os\nvalue='\xff'\n",
        ] {
            assert!(Inspector::default().member("bin/tool", data, 0).is_err());
        }
        let mut data = vec![0; 22];
        data[..2].copy_from_slice(&3495_u16.to_le_bytes());
        data[2..4].copy_from_slice(b"\r\n");
        assert!(
            Inspector::default()
                .member("cache-entry", &data, 0)
                .is_err()
        );
    }
    #[test]
    fn inspects_nested_archives_and_hidden_image_layers() {
        use std::io::Write;
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gzip.write_all(&tar(&[("entry", b"def run():\n    return 1\n")]))
            .unwrap();
        assert!(
            Inspector::default()
                .member("resources", &gzip.finish().unwrap(), 0)
                .is_err()
        );
        let lower = tar(&[("usr/bin/tool", b"#!/usr/bin/python3\n")]);
        let upper = tar(&[("usr/bin/.wh.tool", b"")]);
        let manifest = br#"[{"Config":"config","Layers":["lower","upper"]}]"#;
        let image = tar(&[
            ("manifest.json", manifest),
            ("config", br#"{"config":{}}"#),
            ("lower", &lower),
            ("upper", &upper),
        ]);
        assert!(Inspector::default().image(image.as_slice()).is_err());
    }
    #[test]
    fn permits_licenses_and_frontend_javascript() {
        for data in [
            b"Python Software Foundation\n".as_slice(),
            b"import React from 'react';\nexport default () => <div/>;",
            b"import {x} from './module.js';\nclass App extends React.Component {}",
            b"class App { constructor() { return 1; } }",
        ] {
            Inspector::default().member("notices.txt", data, 0).unwrap();
        }
    }

    #[test]
    fn compressed_licenses_are_data_but_renamed_zip_source_is_rejected() {
        use std::io::Write;
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gzip.write_all(b"Python Software Foundation\n").unwrap();
        Inspector::default()
            .member("notices.txt.gz", &gzip.finish().unwrap(), 0)
            .unwrap();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("entry", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"import os\n").unwrap();
        assert!(
            Inspector::default()
                .member("resources", &zip.finish().unwrap().into_inner(), 0)
                .is_err()
        );
    }

    #[test]
    fn requires_the_exact_inspected_payload_in_the_native_asset() {
        let temporary = tempfile::tempdir().unwrap();
        let archive = temporary.path().join("payload.tar");
        let asset = temporary.path().join("asset");
        let bytes = tar(&[("notices.txt", b"MIT License\n")]);
        fs::write(&archive, &bytes).unwrap();
        let mut embedded = b"native fixture prefix".to_vec();
        embedded.extend_from_slice(&bytes);
        fs::write(&asset, embedded).unwrap();
        inspect("archive", &archive, Some(&asset)).unwrap();
        fs::write(&asset, b"different payload").unwrap();
        assert!(inspect("archive", &archive, Some(&asset)).is_err());
    }

    #[test]
    fn malformed_image_commands_cannot_bypass_inspection() {
        let layer = tar(&[("usr/bin/tool", b"native fixture")]);
        let manifest = br#"[{"Config":"config","Layers":["layer"]}]"#;
        let image = tar(&[
            ("manifest.json", manifest),
            ("config", br#"{"config":{"Entrypoint":"python3"}}"#),
            ("layer", &layer),
        ]);
        assert!(Inspector::default().image(image.as_slice()).is_err());
    }
}
