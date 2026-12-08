//! Run with rustc --edition=2024 --test on a native Windows runner.
#![cfg(windows)]
#[path = "../../crates/kernel/src/filesystem/windows.rs"]
mod windows;

use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn acquire(path: &Path) -> io::Result<Vec<File>> {
    let path = path.canonicalize()?;
    let mut locks = Vec::new();
    windows::acquire(&path, &mut locks)?;
    Ok(locks)
}
#[test]
fn holder() {
    let Some(path) = env::var_os("FG_WIN_GRANT_TEST_DIR") else {
        return;
    };
    let _grant = acquire(Path::new(&path)).unwrap();
    println!("GRANT_READY");
    io::stdout().flush().unwrap();
    std::thread::sleep(Duration::from_secs(35));
}

#[test]
fn process_ownership_and_crash_cleanup() {
    let root = env::temp_dir().join(format!("fg-grants-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());
    let granted = root.join("Records");
    let child = granted.join("child");
    let sibling = root.join("other");
    fs::create_dir_all(&child).unwrap();
    fs::create_dir(&sibling).unwrap();
    let junction = root.join("alias");
    assert!(
        Command::new("cmd")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&granted)
            .status()
            .unwrap()
            .success()
    );
    let mut owner = Command::new(env::current_exe().unwrap())
        .args(["--exact", "holder", "--nocapture"])
        .env("FG_WIN_GRANT_TEST_DIR", &granted)
        .env("TEMP", &sibling)
        .env("TMP", &sibling)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let output = io::BufReader::new(owner.stdout.take().unwrap());
    assert!(
        output
            .lines()
            .map_while(Result::ok)
            .any(|s| s.contains("GRANT_READY")),
        "child could not acquire directory"
    );
    for conflict in [&granted, &root, &child, &junction, &root.join("records")] {
        assert!(acquire(conflict).is_err(), "overlap accepted: {conflict:?}");
    }
    let drive = ('P'..='Z')
        .rev()
        .map(|c| format!("{c}:"))
        .find(|d| !Path::new(&format!(r"{d}\")).exists())
        .expect("free test drive");
    assert!(
        Command::new("subst")
            .arg(&drive)
            .arg(&child)
            .status()
            .unwrap()
            .success()
    );
    struct Drive(String);
    impl Drop for Drive {
        fn drop(&mut self) {
            let _ = Command::new("subst").arg(&self.0).arg("/D").status();
        }
    }
    let alias_drive = Drive(drive);
    assert!(
        acquire(Path::new(&format!(r"{}\", alias_drive.0))).is_err(),
        "substituted root bypassed ancestor ownership"
    );
    let readers = acquire(&sibling).expect("sibling must remain accessible");
    assert_eq!(
        fs::read_dir(&granted).unwrap().count(),
        1,
        "must not write into the mount"
    );
    assert!(fs::rename(&granted, root.join("replacement")).is_err());
    owner.kill().unwrap();
    owner.wait().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while let Err(e) = acquire(&junction) {
        assert!(
            Instant::now() < deadline,
            "not released on process exit: {e}"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    drop(readers);
    assert!(
        acquire(&root).is_ok(),
        "failed acquisitions must unwind every ancestor"
    );
}

#[test]
fn account_peer() {
    let Some(root) = env::var_os("FG_GRANT_ACCOUNT_ROOT") else {
        return;
    };
    let root = PathBuf::from(root);
    let _sibling =
        acquire(&root.join("readonly")).expect("shared ancestors must admit the second account");
    assert!(
        File::create(root.join("readonly/forbidden")).is_err(),
        "peer must have no write access to this mount"
    );
    let owner = acquire(&root.join("owner"));
    if env::var_os("FG_GRANT_EXPECT_FREE").is_some() {
        owner.expect("other account must obtain the leaf after owner exit");
    } else {
        assert!(owner.is_err(), "two accounts acquired the same leaf");
    }
}
