fn main() {
    println!("cargo:rerun-if-env-changed=FASTGENTIC_CATALOGUE_SCRIPT");
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
        .join("catalogue-app.js.gz.b64");
    if let Some(source) = std::env::var_os("FASTGENTIC_CATALOGUE_SCRIPT") {
        let source = std::path::PathBuf::from(source);
        println!("cargo:rerun-if-changed={}", source.display());
        std::fs::copy(source, output).expect("copy compiled catalogue");
    } else {
        std::fs::write(output, b"").expect("initialise empty catalogue");
    }
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32") {
        return;
    }
    for name in ["describe", "export-definition"] {
        println!("cargo:rustc-link-arg=-Wl,--export=fastgentic:runtime/application@0.1.0#{name}");
    }
    for prefix in ["[async-lift]", "[callback][async-lift]"] {
        println!(
            "cargo:rustc-link-arg=-Wl,--export={prefix}fastgentic:runtime/application@0.1.0#step"
        );
    }
    println!("cargo:rustc-link-arg=-Wl,--export=cabi_realloc");
}
