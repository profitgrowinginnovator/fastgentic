use std::{env, fs, path::PathBuf};

fn main() {
    for name in ["RELEASE_ARCHIVE", "RELEASE_SHA256"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let initializer = match (
        env::var_os("RELEASE_ARCHIVE"),
        env::var("RELEASE_SHA256").ok(),
    ) {
        (Some(file), Some(hash)) => {
            let path = fs::canonicalize(file).expect("missing release archive");
            assert!(hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()));
            println!("cargo:rerun-if-changed={}", path.display());
            format!("(include_bytes!({path:?}), {hash:?})")
        }
        (None, None) => "(&[], \"\")".into(),
        _ => panic!("set both RELEASE_ARCHIVE and RELEASE_SHA256"),
    };
    fs::write(out.join("payload.rs"), initializer).unwrap();
}
