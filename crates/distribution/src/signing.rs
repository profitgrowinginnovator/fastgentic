//! Maintainer signing only. Keys never enter an asset, argument, or error message.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::Write,
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

const PUBLIC: &str = "scripts/binstall/release.pub";

pub(super) fn verify_metadata(message: &[u8], signature: &str) -> Result<()> {
    verify_with_public(message, signature, &fs::read_to_string(PUBLIC)?)
}
pub(super) fn verify_with_public(message: &[u8], signature: &str, public: &str) -> Result<()> {
    use ed25519_dalek::{Signature, VerifyingKey};
    if message.len() > 1 << 20 || signature.len() > 4096 || public.len() > 4096 {
        return Err("oversized signed release metadata".into());
    }
    let packet = |text: &str| -> Result<Vec<u8>> {
        let line = text.lines().nth(1).ok_or("missing signature packet")?;
        Ok(STANDARD
            .decode(line)
            .map_err(|_| "invalid signature packet")?)
    };
    let public = packet(public)?;
    let signature = packet(signature)?;
    if public.len() != 42
        || signature.len() != 74
        || &public[..2] != b"Ed"
        || &signature[..2] != b"Ed"
        || public[2..10] != signature[2..10]
    {
        return Err("untrusted metadata signature identity or mode".into());
    }
    VerifyingKey::from_bytes(public[10..].try_into()?)
        .map_err(|_| "invalid release public key")?
        .verify_strict(
            message,
            &Signature::from_slice(&signature[10..]).map_err(|_| "invalid metadata signature")?,
        )
        .map_err(|_| "release metadata signature verification failed")?;
    Ok(())
}

fn key_bytes(raw: &[u8]) -> Result<Vec<u8>> {
    let text = std::str::from_utf8(raw)
        .map_err(|_| "invalid release key encoding")?
        .trim();
    let decoded;
    let text = if text.starts_with("untrusted comment:") {
        text
    } else {
        let compact: String = text.split_ascii_whitespace().collect();
        decoded = hex::decode(compact).map_err(|_| "invalid release key encoding")?;
        std::str::from_utf8(&decoded)
            .map_err(|_| "invalid release key encoding")?
            .trim()
    };
    let lines: Vec<_> = text.lines().collect();
    if lines.len() != 2 || !lines[0].starts_with("untrusted comment:") {
        return Err("provision the complete two-line Minisign release key".into());
    }
    let packet = STANDARD
        .decode(lines[1])
        .map_err(|_| "invalid Minisign release key packet")?;
    if packet.len() != 158 || !packet.starts_with(b"Ed") {
        return Err("invalid Minisign release key packet".into());
    }
    Ok(format!("{}\n{}\n", lines[0], lines[1]).into_bytes())
}

pub(super) fn environment_key() -> Result<Vec<u8>> {
    let raw = std::env::var("MINISIGN_SECRET_KEY")
        .map_err(|_| "MINISIGN_SECRET_KEY is not provisioned")?;
    key_bytes(raw.as_bytes())
}

fn minisign(args: &[&std::ffi::OsStr], key: Option<&[u8]>) -> Result<()> {
    let mut child = Command::new("minisign")
        .args(args)
        .env_remove("MINISIGN_SECRET_KEY")
        .stdin(if key.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let outcome = (|| -> Result<()> {
        if let Some(key) = key {
            child
                .stdin
                .take()
                .ok_or("missing signing input")?
                .write_all(key)?;
        }
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err("release signing identity failed signature verification".into())
                };
            }
            if started.elapsed() >= Duration::from_secs(60) {
                return Err("release signing operation exceeded 60s".into());
            }
            thread::sleep(Duration::from_millis(25));
        }
    })();
    if outcome.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    outcome
}

fn sign_verify(asset: &Path, signature: &Path, key: &[u8], public: &Path) -> Result<()> {
    sign_verify_mode(asset, signature, key, public, false)
}

pub(super) fn metadata(message: &Path, signature: &Path) -> Result<()> {
    sign_verify_mode(
        message,
        signature,
        &environment_key()?,
        Path::new(PUBLIC),
        true,
    )
}

pub(super) fn sign_verify_mode(
    asset: &Path,
    signature: &Path,
    key: &[u8],
    public: &Path,
    raw: bool,
) -> Result<()> {
    let mut arguments = vec![
        "-S".as_ref(),
        "-s".as_ref(),
        "/dev/stdin".as_ref(),
        "-m".as_ref(),
        asset.as_os_str(),
        "-x".as_ref(),
        signature.as_os_str(),
    ];
    if raw {
        arguments.push("-l".as_ref());
    }
    minisign(&arguments, Some(key))?;
    minisign(
        &[
            "-V".as_ref(),
            "-p".as_ref(),
            public.as_os_str(),
            "-m".as_ref(),
            asset.as_os_str(),
            "-x".as_ref(),
            signature.as_os_str(),
        ],
        None,
    )
}

pub(super) fn preflight() -> Result<()> {
    let key = environment_key()?;
    let stage = tempfile::Builder::new()
        .prefix("fastgentic-signing-check-")
        .tempdir()?;
    let message = stage.path().join("message");
    fs::write(
        &message,
        b"Fastgentic existing release identity preflight\n",
    )?;
    sign_verify(
        &message,
        &stage.path().join("signature"),
        &key,
        Path::new(PUBLIC),
    )?;
    println!(
        "{}",
        json!({"stage":"release-signing-preflight","passed":true})
    );
    Ok(())
}

pub(super) fn sign(directory: &Path, version: &str) -> Result<()> {
    let key = environment_key()?;
    sign_assets(directory, version, &key, Path::new(PUBLIC))
}

fn sign_assets(directory: &Path, version: &str, key: &[u8], public: &Path) -> Result<()> {
    let mut names: Vec<String> = TARGETS
        .iter()
        .map(|target| {
            format!(
                "fastgentic-{target}{}",
                if target.contains("windows") {
                    ".exe"
                } else {
                    ""
                }
            )
        })
        .collect();
    // Preserve compatibility with the historical tool-bootstrap release.
    if version == "0.2.0" {
        names.extend(
            TARGETS
                .iter()
                .filter(|target| ![MAC, LINUX].contains(target))
                .map(|target| format!("fastgentic-engines-{target}.zip")),
        );
    }
    for name in &names {
        if !directory.join(name).symlink_metadata()?.is_file() {
            return Err("missing regular qualified native release asset".into());
        }
    }
    let stage = tempfile::tempdir_in(directory)?;
    for name in &names {
        sign_verify(
            &directory.join(name),
            &stage.path().join(format!("{name}.sig")),
            key,
            public,
        )?;
    }
    for name in &names {
        fs::rename(
            stage.path().join(format!("{name}.sig")),
            directory.join(format!("{name}.sig")),
        )?;
    }
    println!(
        "{}",
        json!({"stage":"release-signing","passed":true,"assets":names.len(),"version":version})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_encoding_and_packet_validation_do_not_expose_input() {
        let mut packet = vec![0; 158];
        packet[..2].copy_from_slice(b"Ed");
        let key = format!("untrusted comment: fixture\n{}\n", STANDARD.encode(&packet));
        assert_eq!(key_bytes(key.as_bytes()).unwrap(), key.as_bytes());
        assert_eq!(
            key_bytes(hex::encode(&key).as_bytes()).unwrap(),
            key.as_bytes()
        );
        for invalid in [
            "private-canary",
            "untrusted comment: private-canary\ninvalid!",
            "",
        ] {
            let error = key_bytes(invalid.as_bytes()).unwrap_err().to_string();
            assert!(!error.contains("private-canary"));
        }
        packet[0] = b'X';
        let wrong = format!("untrusted comment: fixture\n{}", STANDARD.encode(packet));
        assert!(key_bytes(wrong.as_bytes()).is_err());
    }

    #[test]
    #[ignore = "requires the native minisign publisher tool; uses throwaway keys only"]
    fn real_signatures_reject_tampering_and_the_wrong_identity() {
        let stage = tempfile::tempdir().unwrap();
        let key = stage.path().join("key");
        let public = stage.path().join("public");
        assert!(
            Command::new("minisign")
                .args(["-G", "-E", "-W", "-s"])
                .arg(&key)
                .arg("-p")
                .arg(&public)
                .stdout(Stdio::null())
                .status()
                .unwrap()
                .success()
        );
        let secret = key_bytes(&fs::read(&key).unwrap()).unwrap();
        let assets = stage.path().join("assets");
        let production_public = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PUBLIC);
        assert!(production_public.is_file());
        fs::create_dir(&assets).unwrap();
        for target in TARGETS {
            let suffix = if target.contains("windows") {
                ".exe"
            } else {
                ""
            };
            fs::write(
                assets.join(format!("fastgentic-{target}{suffix}")),
                b"signing test fixture",
            )
            .unwrap();
        }
        assert!(sign_assets(&assets, "0.3.0", &secret, &production_public).is_err());
        assert_eq!(fs::read_dir(&assets).unwrap().count(), 6);
        sign_assets(&assets, "0.3.0", &secret, &public).unwrap();
        assert_eq!(fs::read_dir(&assets).unwrap().count(), 12);
        let message = stage.path().join("message");
        let signature = stage.path().join("signature");
        fs::write(&message, b"qualified fixture").unwrap();
        sign_verify(&message, &signature, &secret, &public).unwrap();
        assert!(
            verify_with_public(
                b"qualified fixture",
                &fs::read_to_string(&signature).unwrap(),
                &fs::read_to_string(&public).unwrap()
            )
            .is_err(),
            "prehashed asset signatures cannot attest raw metadata"
        );
        sign_verify_mode(&message, &signature, &secret, &public, true).unwrap();
        verify_with_public(
            b"qualified fixture",
            &fs::read_to_string(&signature).unwrap(),
            &fs::read_to_string(&public).unwrap(),
        )
        .unwrap();
        assert!(
            verify_with_public(
                b"changed qualification",
                &fs::read_to_string(&signature).unwrap(),
                &fs::read_to_string(&public).unwrap()
            )
            .is_err()
        );
        assert!(sign_verify(&message, &signature, &secret, &production_public).is_err());
        fs::write(&message, b"tampered fixture").unwrap();
        assert!(
            minisign(
                &[
                    "-V".as_ref(),
                    "-p".as_ref(),
                    public.as_os_str(),
                    "-m".as_ref(),
                    message.as_os_str(),
                    "-x".as_ref(),
                    signature.as_os_str()
                ],
                None
            )
            .is_err()
        );
    }
}
