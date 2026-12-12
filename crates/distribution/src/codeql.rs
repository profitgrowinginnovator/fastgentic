//! Keep the existing CodeQL category and exact-commit release gate intact.
use super::*;
use std::{
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

fn successful_analysis(analyses: &Value, commit: &str) -> Result<Option<Value>> {
    let analyses = analyses
        .as_array()
        .ok_or("invalid CodeQL analysis response")?;
    for analysis in analyses {
        if analysis["commit_sha"] == commit && analysis["category"] == "/language:rust" {
            if analysis["error"] != "" {
                return Err("Rust CodeQL analysis reported an error; publication blocked".into());
            }
            return Ok(Some(
                analysis["id"]
                    .as_u64()
                    .ok_or("CodeQL analysis omitted its identity")?
                    .into(),
            ));
        }
    }
    Ok(None)
}

fn analyses(repository: &str) -> Result<Value> {
    let output = tempfile::tempfile()?;
    let mut child = Command::new("gh")
        .args([
            "api",
            &format!("repos/{repository}/code-scanning/analyses?ref=refs/heads/main&per_page=100"),
        ])
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(Stdio::null())
        .spawn()?;
    let result = (|| -> Result<Value> {
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                if !status.success() {
                    return Err("GitHub CodeQL query failed; publication blocked".into());
                }
                break;
            }
            if started.elapsed() >= Duration::from_secs(60) {
                return Err("GitHub CodeQL query exceeded 60s; publication blocked".into());
            }
            thread::sleep(Duration::from_millis(100));
        }
        use std::io::{Seek, SeekFrom};
        let mut output = output;
        if output.metadata()?.len() > 16 << 20 {
            return Err("oversized CodeQL response".into());
        }
        output.seek(SeekFrom::Start(0))?;
        Ok(serde_json::from_reader(output)?)
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    result
}

pub(super) fn wait() -> Result<()> {
    let repository = std::env::var("GITHUB_REPOSITORY")?;
    let commit = std::env::var("GITHUB_SHA")?;
    if repository.split('/').count() != 2
        || repository.split('/').any(str::is_empty)
        || !repository
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
        || ![40, 64].contains(&commit.len())
        || !commit.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("invalid release repository or immutable commit".into());
    }
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(1200) {
        if let Some(id) = successful_analysis(&analyses(&repository)?, &commit)? {
            println!(
                "{}",
                json!({"commit":commit,"rust_codeql":"success","analysis":id})
            );
            return Ok(());
        }
        println!("Waiting for this commit's /language:rust CodeQL upload");
        thread::sleep(Duration::from_secs(30));
    }
    Err("Rust CodeQL configuration unavailable after 20 minutes; publication blocked".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_success_for_the_exact_commit_and_rust_category() {
        let wrong = json!([
            {"commit_sha":"other","category":"/language:rust","id":1,"error":""},
            {"commit_sha":"candidate","category":"/language:javascript-typescript","id":2,"error":""}
        ]);
        assert!(successful_analysis(&wrong, "candidate").unwrap().is_none());
        let good =
            json!([{"commit_sha":"candidate","category":"/language:rust","id":3,"error":""}]);
        assert_eq!(
            successful_analysis(&good, "candidate").unwrap(),
            Some(json!(3))
        );
        let failed = json!([{"commit_sha":"candidate","category":"/language:rust","id":4,"error":"analysis failed"}]);
        assert!(successful_analysis(&failed, "candidate").is_err());
    }
}
