fn main() {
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
