use ed25519_dalek::SigningKey;
use fastgentic_compiler::{Tools, compile};
use std::path::Path;
#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 1 || args.get(1).is_some_and(|v| v == "--help") {
        println!(
            "fastgentic-compiler embed-definition INPUT.json OUT.wat\nfastgentic-compiler build APP.json REGISTRY_DIR OUT_DIR [KEY_ID KEY_SEED_FILE TENANT CONTRACT EXPIRY_UNIX_MS [CAPABILITY]]\nSigning seeds are explicit operator-provided offline files; no default key is installed."
        );
        return Ok(());
    }
    if args[1] == "embed-definition" && args.len() == 4 {
        fastgentic_compiler::embed_definition(Path::new(&args[2]), Path::new(&args[3]))?;
        return Ok(());
    }
    if args[1] != "build" || ![5, 10, 11].contains(&args.len()) {
        return Err("invalid command; use --help".into());
    }
    let product = compile(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &Tools::qualified(),
    )
    .await?;
    if args.len() >= 10 {
        let seed: [u8; 32] = std::fs::read(&args[6])?
            .try_into()
            .map_err(|_| "signing seed must be exactly 32 bytes")?;
        let release = product.sign_entry(
            args.get(10).unwrap_or(&product.capability),
            args[5].clone(),
            &SigningKey::from_bytes(&seed),
            args[7].clone(),
            args[8].clone(),
            args[9].parse()?,
        )?;
        std::fs::write(
            Path::new(&args[4]).join("application.release.json"),
            release,
        )?;
    }
    println!("{}", product.lock.definition_sha256);
    Ok(())
}
