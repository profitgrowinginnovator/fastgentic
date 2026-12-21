//! Offline policy simulation. Never dispatches a request or grants credentials.
use fastgentic_policy::{Check, Profile, request_digest};
use std::{fs::File, io::Read};

fn input<R: Read, T: serde::de::DeserializeOwned>(source: R, limit: u64) -> Option<T> {
    let mut buf = Vec::new();
    source.take(limit + 1).read_to_end(&mut buf).ok()?;
    if buf.len() as u64 > limit {
        return None;
    }
    serde_json::from_slice(&buf).ok()
}
fn main() -> Result<(), &'static str> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [op, file] = args.as_slice() else {
        return Err("usage: fastgentic-policy simulate PROFILE < CHECK");
    };
    if op != "simulate" {
        return Err("unknown operation");
    }
    let profile: Profile = input(File::open(file).map_err(|_| "cannot open profile")?, 524288)
        .ok_or("invalid profile")?;
    let check: Check = input(std::io::stdin().lock(), 8192).ok_or("invalid check")?;
    let engine = profile.engine().map_err(|_| "policy rejected")?;
    println!(
        "{}",
        serde_json::json!({"simulation":true,"request":request_digest(&check),"allow":engine.simulate(&check)})
    );
    Ok(())
}
