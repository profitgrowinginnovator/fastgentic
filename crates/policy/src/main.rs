//! Offline policy selection and simulation. Never dispatches a business request.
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
    if let [op] = args.as_slice()
        && (op == "preview-preparation" || op == "preview-discovery")
    {
        if op == "preview-discovery" {
            let read: fastgentic_policy::advice::QueueRead =
                input(std::io::stdin().lock(), 32768).ok_or("invalid discovery")?;
            let check = read.preview().map_err(|_| "invalid discovery")?;
            println!("{}", serde_json::json!({"check":check}));
            return Ok(());
        }
        let preparation: fastgentic_policy::advice::Preparation =
            input(std::io::stdin().lock(), 32768).ok_or("invalid preparation")?;
        let check = preparation.preview().map_err(|_| "invalid preparation")?;
        println!("{}", serde_json::json!({"check":check}));
        return Ok(());
    }
    if let [op, file, directory] = args.as_slice()
        && (op == "plan-reservation" || op == "plan-preparation" || op == "plan-discovery")
    {
        let profile: Profile = input(File::open(file).map_err(|_| "cannot open profile")?, 524288)
            .ok_or("invalid profile")?;
        if op == "plan-discovery" {
            let read: fastgentic_policy::advice::QueueRead =
                input(std::io::stdin().lock(), 32768).ok_or("invalid discovery")?;
            let plan = read
                .plan(profile, directory.as_ref())
                .map_err(|_| "discovery denied")?;
            println!("{plan}");
            return Ok(());
        }
        if op == "plan-preparation" {
            let preparation: fastgentic_policy::advice::Preparation =
                input(std::io::stdin().lock(), 32768).ok_or("invalid preparation")?;
            let plan = preparation
                .plan(profile, directory.as_ref())
                .map_err(|_| "preparation denied")?;
            println!("{plan}");
            return Ok(());
        }
        let reservation: fastgentic_policy::advice::Reservation =
            input(std::io::stdin().lock(), 32768).ok_or("invalid reservation")?;
        let plan = reservation
            .plan(profile, directory.as_ref())
            .map_err(|_| "reservation denied")?;
        println!("{plan}");
        return Ok(());
    }
    if let [op, file] = args.as_slice()
        && op == "discover-scopes"
    {
        let discovery: fastgentic_policy::advice::Discovery =
            input(File::open(file).map_err(|_| "cannot open discovery")?, 8192)
                .ok_or("invalid discovery")?;
        let scopes = discovery.scopes().ok_or("invalid discovery")?;
        println!("{}", serde_json::json!({"permissions":scopes}));
        return Ok(());
    }
    if let [op, file] = args.as_slice()
        && (op == "prepare-scopes" || op == "reserve-scopes")
    {
        use fastgentic_policy::advice::{Assignment, Ticket};
        let assignment: Assignment = input(
            File::open(file).map_err(|_| "cannot open assignment")?,
            8192,
        )
        .ok_or("invalid assignment")?;
        let ticket: Option<Ticket> = if op == "reserve-scopes" {
            Some(input(std::io::stdin().lock(), 8192).ok_or("invalid ticket")?)
        } else {
            None
        };
        let scopes = assignment
            .scopes(ticket.as_ref())
            .ok_or("invalid assignment or mismatched ticket")?;
        println!("{}", serde_json::json!({"permissions":scopes}));
        return Ok(());
    }
    if let [op, file, directory, original, extraction] = args.as_slice()
        && op == "stage-evidence"
    {
        let profile: Profile = input(File::open(file).map_err(|_| "cannot open profile")?, 524288)
            .ok_or("invalid profile")?;
        let check: Check = input(std::io::stdin().lock(), 8192).ok_or("invalid check")?;
        profile
            .stage_evidence(
                directory.as_ref(),
                &check,
                original.as_ref(),
                extraction.as_ref(),
            )
            .map_err(|_| "evidence rejected")?;
        println!(
            "{}",
            serde_json::json!({"staged":true,"request":request_digest(&check)})
        );
        return Ok(());
    }
    if let [op, file, directory, expected] = args.as_slice()
        && op == "install-floor"
    {
        let revision = expected
            .to_str()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or("invalid expected revision")?;
        let profile: Profile = input(File::open(file).map_err(|_| "cannot open profile")?, 524288)
            .ok_or("invalid profile")?;
        let active=profile.install_floor(std::path::Path::new(directory),revision)
            .map_err(|_|"policy selection failed. Check the trusted profile, storage and current revision before retrying")?;
        println!("{}", serde_json::json!({"revision":active}));
        return Ok(());
    }
    let [op, file] = args.as_slice() else {
        return Err(
            "usage: fastgentic-policy preview-discovery < READ or fastgentic-policy plan-discovery PROFILE DIRECTORY < READ or fastgentic-policy preview-preparation < PREPARATION or fastgentic-policy plan-preparation PROFILE DIRECTORY < PREPARATION or fastgentic-policy plan-reservation PROFILE DIRECTORY < RESERVATION or fastgentic-policy discover-scopes DISCOVERY or fastgentic-policy prepare-scopes ASSIGNMENT or fastgentic-policy reserve-scopes ASSIGNMENT < TICKET or fastgentic-policy simulate PROFILE < CHECK or fastgentic-policy install-floor PROFILE DIRECTORY EXPECTED_REVISION or fastgentic-policy stage-evidence PROFILE DIRECTORY ORIGINAL EXTRACTION < CHECK",
        );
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
