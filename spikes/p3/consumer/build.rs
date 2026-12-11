fn main() {
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32") {
        return;
    }
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]concurrent");
    println!("cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]concurrent");
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]https");
    println!("cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]https");
    println!("cargo:rustc-link-arg=-Wl,--export=cabi_realloc");
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]run");
    println!("cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]run");
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]streaming");
    println!("cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]streaming");
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]cancel-stream");
    println!("cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]cancel-stream");
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]nested");
    println!("cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]nested");
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]hold");
    println!("cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]hold");
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]filesystem");
    println!("cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]filesystem");
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]tcp");
    println!("cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]tcp");
}
