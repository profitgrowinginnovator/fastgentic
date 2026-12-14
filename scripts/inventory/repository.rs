use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

pub(super) struct TrackedFile {
    pub(super) path: String,
    object: String,
}

pub(super) fn git(root: &Path, arguments: &[&str]) -> Result<String, String> {
    let bytes = git_bytes(root, arguments)?;
    String::from_utf8(bytes)
        .map(|value| value.trim().to_owned())
        .map_err(|error| format!("git output is not UTF-8: {error}"))
}

fn command(root: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .env("GIT_NO_LAZY_FETCH", "1")
        .arg("--no-replace-objects")
        .arg("-C")
        .arg(root);
    command
}

fn git_bytes(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = command(root)
        .args(args)
        .output()
        .map_err(|error| format!("could not run Git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
}

pub(super) fn tracked_files(root: &Path, commit: &str) -> Result<Vec<TrackedFile>, String> {
    let tree = git_bytes(root, &["ls-tree", "-r", "-z", "--full-tree", commit])?;
    tree.split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .map(|record| {
            let record = std::str::from_utf8(record)
                .map_err(|error| format!("tracked path is not UTF-8: {error}"))?;
            let (metadata, path) = record
                .split_once('\t')
                .ok_or_else(|| "malformed Git tree record".to_owned())?;
            let mut metadata = metadata.split_whitespace();
            match (
                metadata.next(),
                metadata.next(),
                metadata.next(),
                metadata.next(),
            ) {
                (Some("100644" | "100755"), Some("blob"), Some(object), None) => Ok(TrackedFile {
                    path: path.to_owned(),
                    object: object.to_owned(),
                }),
                _ => Err(format!("tracked path {path} is not a regular Git blob")),
            }
        })
        .collect()
}

// Request one blob and read it fully before requesting the next. This avoids
// buffering the entire Git tree's contents or growing either pipe indefinitely.
pub(super) fn read_blobs(
    root: &Path,
    files: Vec<TrackedFile>,
    mut visit: impl FnMut(String, Vec<u8>) -> Result<(), String>,
) -> Result<(), String> {
    let mut child = command(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("could not start Git blob reader: {error}"))?;
    let result: Result<(), String> = (|| {
        let mut input = child.stdin.take().ok_or("missing Git request pipe")?;
        let mut output = BufReader::new(child.stdout.take().ok_or("missing Git response pipe")?);
        for file in files {
            let bytes = read_blob(&mut input, &mut output, &file.object)
                .map_err(|error| format!("cannot inventory {}: {error}", file.path))?;
            visit(file.path, bytes)?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child
        .wait()
        .map_err(|error| format!("could not wait for Git blob reader: {error}"))?;
    result?;
    if !status.success() {
        return Err(format!("Git blob reader exited with {status}"));
    }
    Ok(())
}

fn read_blob(
    input: &mut ChildStdin,
    output: &mut BufReader<ChildStdout>,
    object: &str,
) -> Result<Vec<u8>, String> {
    writeln!(input, "{object}").map_err(|error| error.to_string())?;
    let mut header = String::new();
    output
        .read_line(&mut header)
        .map_err(|error| error.to_string())?;
    let mut fields = header.split_whitespace();
    let size = match (fields.next(), fields.next(), fields.next(), fields.next()) {
        (Some(actual), Some("blob"), Some(size), None) if actual == object => {
            size.parse::<usize>().map_err(|error| error.to_string())?
        }
        _ => return Err(format!("unexpected Git response for {object}")),
    };
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(size)
        .map_err(|error| format!("could not allocate {size} bytes: {error}"))?;
    output
        .take(size as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    let mut terminator = [0];
    if bytes.len() != size || output.read_exact(&mut terminator).is_err() || terminator != *b"\n" {
        return Err(format!("truncated Git response for {object}"));
    }
    Ok(bytes)
}
