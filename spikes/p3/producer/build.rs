fn main() {
    println!("cargo:rustc-link-arg=-Wl,--export=fastgentic:probe/echo@0.1.0#[constructor]token");
    println!("cargo:rustc-link-arg=-Wl,--export=fastgentic:probe/echo@0.1.0#[method]token.get");
    println!("cargo:rustc-link-arg=-Wl,--export=fastgentic:probe/echo@0.1.0#[dtor]token");
    println!("cargo:rustc-link-arg=-Wl,--export=cabi_realloc");
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]fastgentic:probe/echo@0.1.0#exchange");
    println!(
        "cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]fastgentic:probe/echo@0.1.0#exchange"
    );
    println!("cargo:rustc-link-arg=-Wl,--export=[async-lift]fastgentic:probe/echo@0.1.0#source");
    println!(
        "cargo:rustc-link-arg=-Wl,--export=[callback][async-lift]fastgentic:probe/echo@0.1.0#source"
    );
    println!("cargo:rustc-link-arg=-Wl,--export=fastgentic:probe/echo@0.1.0#stats");
    println!("cargo:rustc-link-arg=-Wl,--export=fastgentic:probe/echo@0.1.0#mark");
    println!("cargo:rustc-link-arg=-Wl,--export=fastgentic:probe/echo@0.1.0#allocate");
}
