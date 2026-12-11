fn main() {
    if std::env::var("TARGET").as_deref() == Ok("wasm32-wasip3") {
        cc::Build::new()
            .file("vendor/wasm32-wasi-vfs.c")
            .include(std::env::var_os("DEP_SQLITE3_INCLUDE").expect("pinned SQLite headers"))
            .define("_WASI_EMULATED_GETPID", None)
            .compile("fastgentic_wasi_vfs");
        println!("cargo:rerun-if-changed=vendor/wasm32-wasi-vfs.c");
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
