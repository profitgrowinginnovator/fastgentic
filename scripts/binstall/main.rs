// The crates.io source installation uses the same verified bundle as cargo-binstall.
#[cfg(unix)]
fn main() -> std::process::ExitCode {
    use std::{os::unix::process::CommandExt, process::Command};
    let target = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "aarch64-apple-darwin"
    } else if cfg!(all(
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    )) {
        "x86_64-unknown-linux-gnu"
    } else {
        eprintln!("fastgentic: supported targets are Apple Silicon macOS and x86-64 GNU/Linux");
        return std::process::ExitCode::FAILURE;
    };
    let err = Command::new("python3")
        .args([
            "-I",
            "-c",
            concat!(
                include_str!("launcher.py"),
                "\nmain(json.loads(sys.argv[1])[sys.argv[2]], sys.argv[3:])"
            ),
            include_str!("targets.json"),
            target,
        ])
        .args(std::env::args_os().skip(1))
        .exec();
    eprintln!("fastgentic: install Python 3.11 or later and retry: {err}");
    std::process::ExitCode::FAILURE
}

#[cfg(not(unix))]
compile_error!("Fastgentic currently supports Apple Silicon macOS and x86-64 GNU/Linux.");
