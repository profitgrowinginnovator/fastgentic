// cargo install resolves the same platform binary as cargo-binstall.
use std::process::Command;
fn main() -> std::io::Result<()> {
    let mut cmd = Command::new(if cfg!(windows) { "python" } else { "python3" });
    cmd.args([
        "-I",
        "-c",
        include_str!("fetch.py"),
        env!("FASTGENTIC_TARGET"),
        include_str!("assets.json"),
    ]);
    cmd.args(std::env::args_os().skip(1));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(cmd.exec())
    }
    #[cfg(windows)]
    std::process::exit(cmd.status()?.code().unwrap_or(1))
}
