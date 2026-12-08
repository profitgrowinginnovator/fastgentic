// Installed by cargo-binstall. The embedded archive contains the complete platform release.
use std::io::{ErrorKind, Write};
use std::process::{Command, Stdio};

fn start() -> std::io::Result<()> {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let mut installer = Command::new(python)
        .args([
            "-I",
            "-c",
            include_str!("install.py"),
            env!("RELEASE_SHA256"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let result = installer
        .stdin
        .take()
        .unwrap()
        .write_all(include_bytes!(env!("RELEASE_ARCHIVE")));
    // A warm cache needs no bytes. The installer closes the pipe in that case.
    if let Err(err) = result
        && err.kind() != ErrorKind::BrokenPipe
    {
        return Err(err);
    }
    let output = installer.wait_with_output()?;
    if !output.status.success() {
        std::process::exit(output.status.code().unwrap_or(1));
    }
    let path = String::from_utf8(output.stdout).map_err(std::io::Error::other)?;
    let mut cli = Command::new(path.trim_end());
    cli.args(std::env::args_os().skip(1));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(cli.exec())
    }
    #[cfg(windows)]
    std::process::exit(cli.status()?.code().unwrap_or(1))
}
fn main() {
    if let Err(err) = start() {
        eprintln!("fastgentic: install Python 3.11+ and ensure it is on PATH: {err}");
        std::process::exit(1);
    }
}
