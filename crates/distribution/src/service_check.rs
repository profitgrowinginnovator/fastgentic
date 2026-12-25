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
        // Keep the timeout and cleanup path for slow builds. A fixed 50 ms
        // poll adds almost an entire warm call to some CLI observations.
        let interval = if started.elapsed() < Duration::from_millis(500) {
            2
        } else {
            50
        };
        thread::sleep(Duration::from_millis(interval));
    }
}

fn command(asset: &Path, root: &Path, cwd: &Path) -> Command {
    let mut command = Command::new(asset);
    command
        .current_dir(cwd)
        .env("PATH", root.join("empty-path"))
        .env_remove("FASTGENTIC_REGISTRY")
        .env_remove("FASTGENTIC_ENV")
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

fn start_project(
    asset: &Path,
    root: &Path,
    project: &Path,
    watch: bool,
    capability: &str,
) -> Result<OwnedChild> {
    let ready_path = root.join("server.stdout");
    let mut service = command(asset, root, project);
    service.args(["run", "application.wasm", "--profile", "local"]);
    if watch {
        service.args(["--watch", "application.json"]);
    }
    let mut server = OwnedChild(service.stdout(fs::File::create(&ready_path)?).spawn()?);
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
                .is_some_and(|items| items.iter().any(|item| item == capability))
            {
                return Err("signed service did not advertise the requested capability".into());
            }
            break;
        }
        if let Some(status) = server.0.try_wait()? {
            return Err(format!("signed service exited before readiness: {status}").into());
        }
        if started.elapsed() >= Duration::from_secs(240) {
            return Err("signed service readiness exceeded 240s".into());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Ok(server)
}

// Exercise the installed templates, including their actual bundled provider.
fn invoice_startup(asset: &Path, root: &Path) -> Result<()> {
    for name in ["invoice", "invoicev2"] {
        let project = root.join(name);
        let run = |args: &[&str]| {
            let args: Vec<&std::ffi::OsStr> = args.iter().map(|s| s.as_ref()).collect();
            cli(asset, root, &project, &args)
        };
        cli(
            asset,
            root,
            root,
            &[
                "init".as_ref(),
                project.as_os_str(),
                "--example".as_ref(),
                name.as_ref(),
            ],
        )?;
        run(&["build", "application.json", "-o", "application.wasm"])?;
        if run(&["inspect", "application.wasm"])?["verified"] != true {
            return Err("invoice application failed verification".into());
        }
        let stop = |mut server: OwnedChild| -> Result<()> {
            if run(&["stop"])?["stopped"] != true {
                return Err("invoice shutdown failed".into());
            }
            wait(&mut server.0, Duration::from_secs(30), "invoice shutdown")
        };
        let server = start_project(asset, root, &project, false, "invoice.intake")?;
        if name == "invoice" {
            if run(&["invoke", "invoice.validate", "--input", "input.json"])?["status"]
                != "completed"
            {
                return Err("legacy invoice control failed".into());
            }
            stop(server)?;
            continue;
        }
        let scopes = read(project.join("fastgentic.json"))?;
        if scopes["scopes"]
            .as_array()
            .ok_or("missing scopes")?
            .iter()
            .any(|s| s == "deliver:review")
        {
            return Err("submitter has a review grant".into());
        }
        let mut result = run(&["invoke", "invoice.intake", "--input", "input.json"])?;
        let id = result["execution"]
            .as_str()
            .ok_or("missing invoice execution")?
            .to_owned();
        for _ in 0..8 {
            if result["status"] != "runnable" {
                break;
            }
            result = run(&["resume", &id])?;
        }
        if result["execution"] != id
            || result["status"] != "waiting"
            || result["subscription"] != "review"
        {
            return Err("invoice did not reach independent review".into());
        }
        stop(server)?;
        let snapshot = || -> Result<String> {
            let open = |name: &str| {
                rusqlite::Connection::open_with_flags(
                    project.join(".fastgentic").join(name),
                    rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
                )
            };
            let db = open("state-records/business.sqlite")?;
            let seed:(i64,i64,i64)=db.query_row("SELECT count(*), max(c_revision), (SELECT count(*) FROM fg8invoices_outbox WHERE request_id='seed') FROM fg8invoices_e_supplier",[],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?)))?;
            if seed != (1, 1, 1) {
                return Err("invoice supplier seed missing or duplicated".into());
            }
            let state = open("state/executions.sqlite")?;
            Ok(state.query_row(
                "SELECT record FROM executions WHERE id=?1 AND status='Waiting' AND revision=?2",
                rusqlite::params![
                    id,
                    result["revision"]
                        .as_i64()
                        .ok_or("missing review revision")?
                ],
                |row| row.get(0),
            )?)
        };
        let prior = snapshot()?;
        let server = start_project(asset, root, &project, false, "invoice.intake")?;
        let errors = tempfile::NamedTempFile::new()?;
        let mut resume = OwnedChild(
            command(asset, root, &project)
                .args(["resume", &id])
                .stderr(errors.reopen()?)
                .spawn()?,
        );
        if wait(
            &mut resume.0,
            Duration::from_secs(300),
            "resume without decision",
        )
        .is_ok()
            || resume.0.try_wait()?.and_then(|s| s.code()) != Some(1)
            || !fs::read_to_string(errors.path())?.contains("Conflict")
        {
            return Err("resume without independent decision must conflict".into());
        }
        stop(server)?;
        if snapshot()? != prior {
            return Err("pending invoice changed across restart".into());
        }
        println!(
            "{}",
            json!({"stage":"invoice-restart","passed":true,"revision":result["revision"]})
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires the packaged CLI and socket access"]
fn installed_invoice_restart() -> Result<()> {
    let asset = PathBuf::from(std::env::var_os("FASTGENTIC_TEST_CLI").ok_or("missing test CLI")?)
        .canonicalize()?;
    let temp = tempfile::tempdir()?;
    fs::create_dir(temp.path().join("empty-path"))?;
    invoice_startup(&asset, temp.path())
}

pub(super) fn check(asset: &Path, watch: bool, pairs: u8) -> Result<()> {
    let asset = asset.canonicalize()?;
    let temp = tempfile::Builder::new().prefix("fg-installed-").tempdir()?;
    let root = temp.path();
    let project = root.join("hello");
    fs::create_dir(root.join("empty-path"))?;
    let start = Instant::now();
    cli(&asset, root, root, &["init".as_ref(), project.as_os_str()])?;
    let init_ns = start.elapsed().as_nanos();
    if !watch {
        invoice_startup(&asset, root)?;
    }
    let run = |args: &[&str]| {
        let args: Vec<&std::ffi::OsStr> =
            args.iter().map(|arg| std::ffi::OsStr::new(*arg)).collect();
        cli(&asset, root, &project, &args)
    };
    let inventory = run(&["catalogue"])?;
    for kind in ["flow", "sor", "parallel", "worker", "knowledge"] {
        if !inventory["declared_capabilities"][format!("fastgentic.{kind}@1")].is_object() {
            return Err(format!("packaged registry is missing {kind}").into());
        }
    }
    if watch {
        for (example, field, replacement) in [
            (
                "workers",
                "/capabilities/analyst/config/max_output_tokens",
                192,
            ),
            ("knowledge", "/capabilities/knowledge/config/top_k", 1),
        ] {
            let dir = root.join(example);
            cli(
                &asset,
                root,
                root,
                &[
                    "init".as_ref(),
                    dir.as_os_str(),
                    "--example".as_ref(),
                    example.as_ref(),
                ],
            )?;
            let build = || -> Result<String> {
                let built = cli(
                    &asset,
                    root,
                    &dir,
                    &[
                        "build".as_ref(),
                        "application.json".as_ref(),
                        "-o".as_ref(),
                        "application.wasm".as_ref(),
                    ],
                )?;
                let digest = hash(&dir.join("application.wasm"))?;
                if built["sha256"] != digest {
                    return Err("installed catalogue component mismatch".into());
                }
                Ok(digest)
            };
            let source = dir.join("application.json");
            let original = read(&source)?;
            let before = build()?;
            let mut edited = original.clone();
            *edited
                .pointer_mut(field)
                .ok_or("missing catalogue fixture field")? = json!(replacement);
            write(&source, &edited)?;
            if build()? == before {
                return Err(format!("{example} JSON edit did not change the component").into());
            }
            write(&source, &original)?;
            if build()? != before {
                return Err(
                    format!("{example} rebuild did not reproduce the original digest").into(),
                );
            }
        }
    }
    let start = Instant::now();
    run(&[
        "validate",
        "application.json",
        "--write-lock",
        "application.lock.json",
    ])?;
    let validation_ns = start.elapsed().as_nanos();
    let start = Instant::now();
    let build = run(&[
        "build",
        "application.json",
        "-o",
        "application.wasm",
        "--locked",
        "application.lock.json",
    ])?;
    let build_ns = start.elapsed().as_nanos();
    run(&["export", "application.wasm", "-o", "canonical.json"])?;
    let rebuilt = run(&["build", "canonical.json", "-o", "canonical.wasm"])?;
    let digest = hash(&project.join("application.wasm"))?;
    if build["sha256"] != digest
        || rebuilt["sha256"] != digest
        || hash(&project.join("canonical.wasm"))? != digest
    {
        return Err("packaged JSON round trip changed the signed component".into());
    }
    if watch {
        let mut app = read(project.join("application.json"))?;
        app.as_object_mut()
            .ok_or("missing application")?
            .remove("tests");
        let config = &mut app["capabilities"]["echo"]["config"];
        config["fields"]["choice"] = json!("text");
        config["steps"].as_array_mut().ok_or("missing steps")?.push(json!({"op":"human_choice","assignee":"$actor","subscription":"review","choices":["accept","decline"],"into":"choice","timeout_ms":300000}));
        config["outputs"] = json!({"choice":"choice"});
        write(project.join("decision.json"), &app)?;
        run(&["build", "decision.json", "-o", "decision.wasm"])?;
    }
    let start = Instant::now();
    let mut server = start_project(&asset, root, &project, watch, "hello.echo")?;
    let ready_ns = start.elapsed().as_nanos();
    let invoke = || -> Result<Value> {
        let result = run(&["invoke", "hello.echo", "--input", "input.json"])?;
        if result["status"] != "completed" {
            return Err("signed local invocation did not complete".into());
        }
        Ok(serde_json::from_str(
            result["output_json"]
                .as_str()
                .ok_or("missing invocation output")?,
        )?)
    };
    let output = invoke()?;
    let first_response_ns = start.elapsed().as_nanos();
    let mut edits = Vec::new();
    let mut warm_ns = Vec::new();
    let repetitions = 2 * u64::from(pairs);
    if output != json!({"message":"hello"}) {
        return Err("signed local invocation returned an unexpected receipt".into());
    }
    if watch {
        let status = || run(&["status", "--target", "local"]);
        let path = project.join("application.json");
        let original = read(&path)?;
        let mut edited = original.clone();
        edited["capabilities"]["echo"]["config"]["outputs"] = json!({"reply":"message"});
        edited["tests"]["echo"]["expected"] = json!({"reply":"hello"});
        let reply = json!({"reply":"hello"});
        for _ in 0..repetitions {
            let start = Instant::now();
            if invoke()? != output {
                return Err("warm invocation changed the response".into());
            }
            warm_ns.push(start.elapsed().as_nanos());
        }
        // First edit compiles the new digest. Subsequent pairs alternate
        // the two retained versions. Always leave the edited one active
        // for the malformed-source and explicit rollback probes below.
        let mut updated = Value::Null;
        let mut edited_digest = None;
        for index in 0..=repetitions {
            let change = index % 2 == 0;
            let revision = 2 + index;
            let start = Instant::now();
            write(&path, if change { &edited } else { &original })?;
            updated = loop {
                let snapshot = status()?;
                if snapshot["revision"] == revision {
                    break snapshot;
                }
                if snapshot["revision"] != revision - 1
                    || start.elapsed() > Duration::from_secs(240)
                {
                    return Err("watched JSON edit was not approved in sequence".into());
                }
                thread::sleep(Duration::from_millis(if pairs > 0 { 50 } else { 1000 }));
            };
            let approved_ns = start.elapsed().as_nanos();
            let active = updated["approved"]
                .as_str()
                .ok_or("missing approved digest")?;
            let expected = if change {
                edited_digest
                    .get_or_insert_with(|| active.to_owned())
                    .as_str()
            } else {
                digest.as_str()
            };
            if active != expected
                || (change && active == digest)
                || &invoke()? != if change { &reply } else { &output }
            {
                return Err("JSON edit did not reproduce the expected digest and response".into());
            }
            edits.push(
                json!({"revision":revision,"active":active,"approved_ns":approved_ns,
                "first_response_ns":start.elapsed().as_nanos()}),
            );
        }
        fs::write(path, b"{")?;
        thread::sleep(Duration::from_secs(2));
        if status()? != updated || invoke()? != json!({"reply":"hello"}) {
            return Err("invalid source displaced the approved version".into());
        }
        let rollback = run(&[
            "rollback",
            "--target",
            "local",
            "--revision",
            &digest,
            "--yes",
        ])?;
        if rollback["revision"] != 3 + repetitions
            || status()?["approved"] != digest
            || invoke()? != output
        {
            return Err("rollback failed to restore the original application".into());
        }
    }
    if run(&["stop"])?["stopped"] != true {
        return Err("local service did not acknowledge shutdown".into());
    }
    wait(&mut server.0, Duration::from_secs(30), "shutdown")?;
    if !project.join(".fastgentic/state").is_dir() {
        return Err("shutdown removed project state".into());
    }
    println!(
        "{}",
        json!({"watch":watch,"component_sha256":digest,"stopped":true,"stage":"packaged-service","passed":true,"empty_path":true,
            "capability":"hello.echo","output":output,
            "timings":{"init_ns":init_ns,"validation_ns":validation_ns,"build_ns":build_ns,
                "ready_ns":ready_ns,"first_response_ns":first_response_ns,
                "warm_ns":warm_ns,"edits":edits}})
    );
    Ok(())
}

#[cfg(test)]
#[test]
fn watch_samples_are_bounded_and_opt_in() {
    let parse = |extra: &[&str]| {
        Cli::try_parse_from(
            ["dist", "check-service", "candidate"]
                .into_iter()
                .chain(extra.iter().copied()),
        )
    };
    assert!(parse(&[]).is_ok());
    assert!(parse(&["--watch"]).is_ok());
    assert!(parse(&["--watch-pairs", "15"]).is_err());
    assert!(parse(&["--watch", "--watch-pairs", "0"]).is_err());
    assert!(parse(&["--watch", "--watch-pairs", "31"]).is_err());
    assert!(parse(&["--watch", "--watch-pairs", "15"]).is_ok());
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

#[cfg(test)]
mod lifecycle {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn now() -> Result<u64> {
        Ok(SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_millis()
            .try_into()?)
    }

    #[cfg(unix)]
    #[test]
    #[ignore = "requires FASTGENTIC_TEST_INSTALLER with the local OCI profile"]
    fn installed_site_timer_pins_sibling_across_activation_and_rollback() -> Result<()> {
        let asset = PathBuf::from(std::env::var("FASTGENTIC_TEST_INSTALLER")?).canonicalize()?;
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::create_dir(root.join("empty-path"))?;
        cli(&asset, root, root, &["init".as_ref(), "project".as_ref()])?;
        let project = root.join("project");
        let run = |args: &[&str]| {
            let args: Vec<_> = args.iter().map(std::ffi::OsStr::new).collect();
            cli(&asset, root, &project, &args)
        };
        let config = project.join("fastgentic.json");
        let mut settings = read(&config)?;
        settings["scopes"] = json!(["invoke:echo", "invoke:validate"]);
        write(&config, &settings)?;
        let source = project.join("application.json");
        let mut app = read(&source)?;
        app.as_object_mut().unwrap().remove("tests");
        app["capabilities"]["echo"]["permissions"] = json!(["invoke:validate"]);
        app["capabilities"]["echo"]["config"] = json!({
            "fields":{"message":"text","due":"integer"},"inputs":["message","due"],
            "steps":[{"op":"timer","until":"due"},
                {"op":"call","target":"validate","contract":"hello.validate@1",
                "input":{"message":"message"},"output":{"message":"message"}}],
            "outputs":{"message":"message"}
        });
        let mut install = |label: &str| -> Result<String> {
            app["capabilities"]["validate"] = json!({"kind":"fastgentic.flow@1","permissions":[],
                "config":{"fields":{"message":"text"},"inputs":["message"],
                    "steps":[{"op":"set","into":"message","value":label}],
                    "outputs":{"message":"message"}}});
            write(&source, &app)?;
            let wasm = format!("{label}.wasm");
            let layout = format!("{label}.oci");
            run(&["build", "application.json", "-o", &wasm])?;
            run(&["package", &wasm, "-o", &layout])?;
            let installed = run(&[
                "install",
                &layout,
                "site/releases",
                "--trust",
                ".fastgentic/development.pub.pem",
            ])?;
            Ok(installed["manifest"]
                .as_str()
                .ok_or("missing manifest")?
                .into())
        };
        let prior = install("prior")?;
        let next = install("current")?;
        assert_ne!(prior, next);
        for (from, to, expected) in [(&prior, &next, "prior"), (&next, &prior, "current")] {
            run(&["site", "site", "activate", from])?;
            let due = now()? + 60000;
            write(
                project.join("input.json"),
                &json!({"message":"start","due":due}),
            )?;
            let mut state = run(&[
                "site",
                "site",
                "run",
                "active",
                "caller",
                "echo",
                "hello.echo@1",
                "input.json",
            ])?;
            let execution = state["execution"]
                .as_str()
                .ok_or("missing execution")?
                .to_owned();
            let wake = || -> Result<Value> {
                let batch = run(&["site", "site", "wake", "caller"])?;
                Ok(batch
                    .as_array()
                    .and_then(|rows| rows.iter().find(|row| row["execution"] == execution))
                    .ok_or("missing resumed execution")?
                    .clone())
            };
            for _ in 0..4 {
                if state["status"] != "runnable" {
                    break;
                }
                state = wake()?;
            }
            assert_eq!(state["status"], "waiting");
            run(&["site", "site", "activate", to])?;
            thread::sleep(Duration::from_millis(
                due.saturating_sub(now()?).min(60000) + 100,
            ));
            for _ in 0..8 {
                state = wake()?;
                if state["status"] == "completed" {
                    break;
                }
                assert_eq!(state["status"], "runnable");
            }
            assert_eq!(state["status"], "completed");
            assert_eq!(
                serde_json::from_str::<Value>(
                    state["output_json"].as_str().ok_or("missing output")?
                )?,
                json!({"message":expected})
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires FASTGENTIC_TEST_INSTALLER pointing to a current native candidate"]
    fn waiting_execution_survives_upgrade_and_crash() -> Result<()> {
        let asset = PathBuf::from(std::env::var("FASTGENTIC_TEST_INSTALLER")?).canonicalize()?;
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::create_dir(root.join("empty-path"))?;
        cli(&asset, root, root, &["init".as_ref(), "timer".as_ref()])?;
        let project = root.join("timer");
        let run = |args: &[&str]| {
            let args: Vec<_> = args.iter().map(std::ffi::OsStr::new).collect();
            cli(&asset, root, &project, &args)
        };
        let source = project.join("application.json");
        let mut app = read(&source)?;
        app.as_object_mut().unwrap().remove("tests");
        app["capabilities"]["echo"]["config"] = json!({
            "fields":{"message":"text","due":"integer"},"inputs":["message","due"],
            "steps":[{"op":"timer","until":"due"},{"op":"set","into":"message","value":"prior"}],
            "outputs":{"message":"message"}
        });
        write(&source, &app)?;
        let digest =
            run(&["build", "application.json", "-o", "application.wasm"])?["sha256"].clone();
        let server = start_project(&asset, root, &project, true, "hello.echo")?;
        let due = now()? + 30000;
        write(
            project.join("input.json"),
            &json!({"message":"hello","due":due}),
        )?;
        let invoke = || run(&["invoke", "hello.echo", "--input", "input.json"]);
        let resume = |v: &Value| {
            run(&[
                "resume",
                v["execution"].as_str().ok_or("missing execution")?,
            ])
        };
        let mut old = invoke()?;
        for _ in 0..4 {
            if old["status"] != "runnable" {
                break;
            }
            old = resume(&old)?;
        }
        assert_eq!(old["status"], "waiting");
        assert_eq!(resume(&old)?["status"], "waiting");
        app["capabilities"]["echo"]["config"]["steps"][1]["value"] = json!("current");
        write(&source, &app)?;
        let status = || run(&["status", "--target", "local"]);
        let started = Instant::now();
        let approved = loop {
            let s = status()?;
            if s["revision"] == 2 {
                break s;
            }
            if started.elapsed() > Duration::from_secs(240) {
                return Err("timer update not approved".into());
            }
            thread::sleep(Duration::from_secs(1));
        };
        assert_ne!(approved["approved"], digest);
        // Drop kills only this installed service, without a graceful stop.
        drop(server);
        let mut replacement = start_project(&asset, root, &project, true, "hello.echo")?;
        assert_eq!(status()?, approved);
        thread::sleep(Duration::from_millis(
            due.saturating_sub(now()?).min(30000) + 100,
        ));
        let finish = |mut v: Value, expected: &str| -> Result<()> {
            let id = v["execution"].clone();
            for _ in 0..8 {
                if v["status"] == "completed" {
                    break;
                }
                assert!(v["status"] == "waiting" || v["status"] == "runnable");
                v = resume(&v)?;
                assert_eq!(v["execution"], id);
            }
            assert_eq!(v["status"], "completed");
            assert_eq!(
                serde_json::from_str::<Value>(v["output_json"].as_str().ok_or("no output")?)?,
                json!({"message":expected})
            );
            Ok(())
        };
        finish(old, "prior")?;
        finish(invoke()?, "current")?;
        run(&["stop"])?;
        wait(&mut replacement.0, Duration::from_secs(30), "shutdown")
    }
}

#[test]
#[ignore = "requires a current CLI and a private installed tool layout"]
fn clean_starter_builds() -> Result<()> {
    let cli_path =
        PathBuf::from(std::env::var_os("FASTGENTIC_TEST_CLI").ok_or("missing test CLI")?)
            .canonicalize()?;
    let installed =
        PathBuf::from(std::env::var_os("FASTGENTIC_TEST_LIB").ok_or("missing installed tools")?)
            .canonicalize()?;
    let scratch = tempfile::tempdir()?;
    let root = scratch.path().canonicalize()?;
    fs::create_dir(root.join("empty-path"))?;
    let bin = root.join("bin/fastgentic");
    copy(cli_path, &bin)?;
    let lib = root.join("libexec/fastgentic");
    for entry in fs::read_dir(installed)? {
        let file = entry?;
        if file.file_name() != "examples" {
            copy(file.path(), lib.join(file.file_name()))?;
        }
    }
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    build::starter_templates(&lib, &examples)?;
    build::record_templates(&lib, &examples)?;
    for name in ["invoice", "onboarding", "devices", "invoicev2"] {
        cli(
            &bin,
            &root,
            &root,
            &[
                "init".as_ref(),
                name.as_ref(),
                "--example".as_ref(),
                name.as_ref(),
            ],
        )?;
        let project = root.join(name);
        let result = cli(
            &bin,
            &root,
            &project,
            &[
                "build".as_ref(),
                "application.json".as_ref(),
                "-o".as_ref(),
                "application.wasm".as_ref(),
            ],
        )?;
        assert_eq!(result["sha256"], hash(&project.join("application.wasm"))?);
        println!("{name} {}", result["sha256"]);
        if name == "invoice" {
            assert_eq!(fs::read_dir(project.join("statements"))?.count(), 2);
        } else if name == "devices" || name == "invoicev2" {
            assert!(!project.join("statements").exists());
            assert!(read(project.join("fastgentic.json"))?["local_record_contract"].is_object());
        }
    }
    Ok(())
}
