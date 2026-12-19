use fastgentic_host::{HostOperation, ResidentHost};
use std::{io::Read, path::Path};

fn read(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    std::fs::File::open(path)
        .map_err(|_| "cannot open operator file")?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read operator file")?;
    if bytes.len() as u64 > limit {
        return Err("operator file exceeds limit".into());
    }
    Ok(bytes)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 1 || args.get(1).is_some_and(|value| value == "--help") {
        println!(
            "fastgentic-host run DEPLOYMENT.json IDENTITY ROUTE CONTRACT INPUT.json\nfastgentic-host resume DEPLOYMENT.json IDENTITY EXECUTION_ID\nfastgentic-host deliver DEPLOYMENT.json IDENTITY EXECUTION_ID REVISION SUBSCRIPTION EVENT_ID PAYLOAD.json\nfastgentic-host cancel DEPLOYMENT.json IDENTITY EXECUTION_ID REVISION\nOffline deployment configuration is trusted operator input. Authenticate identities before handing requests to this local CLI."
        );
        return Ok(());
    }
    if !matches!(
        (args[1].as_str(), args.len()),
        ("run", 7) | ("resume", 5) | ("deliver", 9) | ("cancel", 6)
    ) {
        return Err("invalid command; use --help".into());
    }
    let host = ResidentHost::load(Path::new(&args[2])).await?;
    let operation = match args[1].as_str() {
        "run" => HostOperation::Run {
            route: args[4].clone(),
            contract: args[5].clone(),
            input: read(Path::new(&args[6]), 65_536)?,
            idempotency_key: None,
        },
        "resume" => HostOperation::Resume {
            execution: args[4].clone(),
            expected_revision: None,
        },
        "deliver" => HostOperation::Deliver {
            execution: args[4].clone(),
            revision: args[5].parse().map_err(|_| "invalid revision")?,
            subscription: args[6].clone(),
            event_id: args[7].clone(),
            payload: String::from_utf8(read(Path::new(&args[8]), 12_000)?)
                .map_err(|_| "invalid event payload")?,
        },
        "cancel" => HostOperation::Cancel {
            execution: args[4].clone(),
            revision: args[5].parse().map_err(|_| "invalid revision")?,
        },
        _ => return Err("invalid command; use --help".into()),
    };
    let output = host.dispatch(&args[3], operation).await?;
    println!(
        "{}",
        String::from_utf8(output).map_err(|_| "invalid UTF-8 output")?
    );
    Ok(())
}
