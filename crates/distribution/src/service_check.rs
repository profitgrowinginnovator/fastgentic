//! Real native installer qualification; never substitute a mocked server.
use super::*;
use std::{
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant},
};

/// Own only this qualification's process. Drop runs on errors and timeouts too.
struct OwnedChild(Child);
impl Drop for OwnedChild {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            // Windows installers supervise a child CLI. Terminate the entire owned tree.
            #[cfg(windows)]
            {
                if let Ok(mut cleanup) = Command::new("taskkill")
                    .args(["/PID", &self.0.id().to_string(), "/T", "/F"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    if wait(&mut cleanup, Duration::from_secs(20), "tree cleanup").is_err() {
                        let _ = cleanup.kill();
                    }
                    let _ = cleanup.wait();
                }
            }
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

fn wait(child: &mut Child, timeout: Duration, stage: &str) -> Result<()> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(());
            }
            return Err(format!("packaged-service {stage} exited with {status}").into());
        }
        if started.elapsed() >= timeout {
            return Err(format!("packaged-service {stage} exceeded {}s", timeout.as_secs()).into());
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn command(asset: &Path, root: &Path, cwd: &Path) -> Command {
    let mut command = Command::new(asset);
    command
        .current_dir(cwd)
        .env("PATH", root.join("empty-path"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("LOCALAPPDATA", root.join("appdata"))
        .stdin(Stdio::null());
    command
}

fn cli(asset: &Path, root: &Path, cwd: &Path, args: &[&std::ffi::OsStr]) -> Result<Value> {
    // A file avoids pipe backpressure and reader threads stranded by descendant processes.
    let output = tempfile::tempfile()?;
    let mut child = OwnedChild(
        command(asset, root, cwd)
            .args(args)
            .stdout(output.try_clone()?)
            .spawn()?,
    );
    wait(&mut child.0, Duration::from_secs(300), "command")?;
    use std::io::{Seek, SeekFrom};
    let mut output = output;
    output.seek(SeekFrom::Start(0))?;
    Ok(serde_json::from_reader(output.take(8 << 20))?)
}

pub(super) fn check(asset: &Path) -> Result<()> {
    let asset = asset.canonicalize()?;
    let temp = tempfile::Builder::new().prefix("fg-installed-").tempdir()?;
    let root = temp.path();
    let project = root.join("hello");
    fs::create_dir(root.join("empty-path"))?;
    cli(&asset, root, root, &["init".as_ref(), project.as_os_str()])?;
    cli(
        &asset,
        root,
        &project,
        &[
            "build".as_ref(),
            "application.json".as_ref(),
            "-o".as_ref(),
            "application.wasm".as_ref(),
        ],
    )?;
    let ready_path = root.join("server.stdout");
    let mut server = OwnedChild(
        command(&asset, root, &project)
            .args(["run", "application.wasm", "--profile", "local"])
            .stdout(fs::File::create(&ready_path)?)
            .spawn()?,
    );
    let started = Instant::now();
    loop {
        let bytes = fs::read(&ready_path)?;
        if bytes.len() > 8 << 20 {
            return Err("packaged-service readiness output exceeded 8 MiB".into());
        }
        if let Some(end) = bytes.iter().position(|byte| *byte == b'\n') {
            let ready: Value = serde_json::from_slice(&bytes[..end])?;
            if !ready["capabilities"]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item == "hello.echo"))
            {
                return Err("signed hello service did not advertise hello.echo".into());
            }
            break;
        }
        if let Some(status) = server.0.try_wait()? {
            return Err(format!("signed hello service exited before readiness: {status}").into());
        }
        if started.elapsed() >= Duration::from_secs(240) {
            return Err("signed hello service readiness exceeded 240s".into());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let result = cli(
        &asset,
        root,
        &project,
        &[
            "invoke".as_ref(),
            "hello.echo".as_ref(),
            "--input".as_ref(),
            "input.json".as_ref(),
        ],
    )?;
    let output: Value = serde_json::from_str(
        result["output_json"]
            .as_str()
            .ok_or("signed local invocation omitted output_json")?,
    )?;
    if result["status"] != "completed" || output != json!({"message":"hello"}) {
        return Err("signed local invocation returned an unexpected receipt".into());
    }
    println!(
        "{}",
        json!({"stage":"packaged-service","passed":true,"empty_path":true,
            "capability":"hello.echo","output":output})
    );
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn timeout_leaves_owned_child_available_for_cleanup() {
        let mut child = OwnedChild(Command::new("/bin/sleep").arg("30").spawn().unwrap());
        let error = wait(&mut child.0, Duration::from_millis(20), "fixture").unwrap_err();
        assert!(error.to_string().contains("fixture exceeded"));
        assert!(child.0.try_wait().unwrap().is_none());
        child.0.kill().unwrap();
        assert!(!child.0.wait().unwrap().success());
    }

    #[test]
    fn failing_process_is_never_reported_as_qualified() {
        let mut child = OwnedChild(Command::new("/usr/bin/false").spawn().unwrap());
        let error = wait(&mut child.0, Duration::from_secs(2), "fixture").unwrap_err();
        assert!(error.to_string().contains("fixture exited with"));
    }
}
