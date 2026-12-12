//! Explicit scoped development administration. Signing keys are unaffected.
use super::*;
use clap::{Args, Subcommand};
use fastgentic_local_values::LocalSecrets;
use fastgentic_provider_contracts::{
    Scope,
    value_secrets::{AdminGrant, AdminOperation},
};
use serde::Serialize;
use std::io::Read;

#[derive(Args, Serialize)]
pub(crate) struct ScopeOptions {
    #[arg(long, default_value = ".")]
    project_root: PathBuf,
    #[arg(long)]
    project: String,
    #[arg(long)]
    application: String,
    #[arg(long)]
    tenant: String,
    /// Explicitly choose plaintext development storage; production is refused.
    #[arg(long)]
    local_development: bool,
}
#[derive(Subcommand, Serialize)]
pub(crate) enum SecretAction {
    /// Add an absent secret using a hidden terminal prompt or --stdin.
    Add {
        name: String,
        #[arg(long)]
        stdin: bool,
    },
    /// Update exactly the current version, including restoring a tombstone.
    Update {
        name: String,
        #[arg(long)]
        expected_version: u64,
        #[arg(long)]
        stdin: bool,
    },
    /// Remove exactly the current version while retaining its tombstone.
    Remove {
        name: String,
        #[arg(long)]
        expected_version: u64,
    },
    /// List names, versions and state; never values.
    List,
}
async fn input(stdin: bool) -> Result<String> {
    let mut bytes = if stdin {
        let mut bytes = Vec::new();
        std::io::stdin().take(4097).read_to_end(&mut bytes)?;
        bytes
    } else {
        terminal_input().await?
    };
    if bytes.len() > 4096 {
        return Err("secret exceeds its byte budget".into());
    }
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
    }
    if bytes.is_empty() {
        return Err("secret value cannot be empty".into());
    }
    String::from_utf8(bytes).map_err(|_| "secret must be UTF-8".into())
}
pub(super) async fn secret(
    options: &ScopeOptions,
    action: &SecretAction,
    environment: Option<&str>,
) -> Result<Value> {
    if !options.local_development {
        return Err("plaintext local secrets require --local-development".into());
    }
    let project_config = options.project_root.join("fastgentic.json");
    let config = if project_config.try_exists()? {
        read(project_config)?
    } else {
        json!({})
    };
    let scope = Scope {
        project: options.project.clone(),
        environment: environment
            .or(config["environment"].as_str())
            .unwrap_or("local")
            .into(),
        application: options.application.clone(),
        tenant: options.tenant.clone(),
    };
    let store = LocalSecrets::open_development(&options.project_root, scope.clone())?;
    if !store.ignored_by_local_rule() {
        eprintln!(
            "Local secret files are plaintext. Existing .gitignore rules do not protect the value directory; exclude it before committing project files."
        );
    }
    if matches!(action, SecretAction::List) {
        return Ok(json!({"schema_version":1,"scope":scope,"secrets":store.operator_metadata()?}));
    }
    let (name, operation, expected, value) = match action {
        SecretAction::Add { name, stdin } => {
            (name, AdminOperation::Add, None, Some(input(*stdin).await?))
        }
        SecretAction::Update {
            name,
            expected_version,
            stdin,
        } => (
            name,
            AdminOperation::Update,
            Some(*expected_version),
            Some(input(*stdin).await?),
        ),
        SecretAction::Remove {
            name,
            expected_version,
        } => (name, AdminOperation::Remove, Some(*expected_version), None),
        SecretAction::List => unreachable!(),
    };
    let grant = AdminGrant {
        actor: "local-operator".into(),
        scope,
        names: [name.clone()].into(),
        operations: [operation].into(),
    };
    let metadata = store.mutate(&grant, "local-operator", name, operation, expected, value)?;
    Ok(json!({"schema_version":1,"secret":metadata}))
}

#[cfg(unix)]
async fn terminal_input() -> Result<Vec<u8>> {
    use rustix::termios::{
        LocalModes, OptionalActions, QueueSelector, Termios, tcflush, tcgetattr, tcsetattr,
    };
    use std::{fs::File, io::IsTerminal, time::Duration};
    use tokio::signal::unix::{SignalKind, signal};
    if !std::io::stdin().is_terminal() {
        return Err("use --stdin for non-interactive secret input".into());
    }
    struct Terminal {
        file: File,
        original: Termios,
    }
    impl Drop for Terminal {
        fn drop(&mut self) {
            // Discard unread pasted input, including on cancellation, before
            // restoring echo. Never leave a value for the invoking shell.
            let _ = tcflush(&self.file, QueueSelector::IFlush);
            let _ = tcsetattr(&self.file, OptionalActions::Now, &self.original);
            let _ = (&self.file).write_all(b"\n");
        }
    }
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut quit = signal(SignalKind::quit())?;
    let mut hangup = signal(SignalKind::hangup())?;
    let fd = rustix::fs::open(
        "/dev/tty",
        rustix::fs::OFlags::RDWR
            | rustix::fs::OFlags::NONBLOCK
            | rustix::fs::OFlags::NOCTTY
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )?;
    let file = File::from(fd);
    let original = tcgetattr(&file)?;
    let mut hidden = original.clone();
    hidden
        .local_modes
        .remove(LocalModes::ECHO | LocalModes::ECHONL);
    let guard = Terminal { file, original };
    tcsetattr(&guard.file, OptionalActions::Now, &hidden)?;
    let terminal = guard;
    (&terminal.file).write_all(b"Secret value: ")?;
    // The pinned Tokio AsyncFd registration requires unsafe I/O invariants.
    // A bounded nonblocking read on a 20 ms tick keeps this human input path
    // cancellable using only safe Rust, without a stranded blocking thread.
    let mut ticks = tokio::time::interval(Duration::from_millis(20));
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut bytes = Vec::new();
    loop {
        tokio::select! {
            _=interrupt.recv()=>return Err("secret input cancelled".into()),
            _=terminate.recv()=>return Err("secret input cancelled".into()),
            _=quit.recv()=>return Err("secret input cancelled".into()),
            _=hangup.recv()=>return Err("secret input cancelled".into()),
            _=ticks.tick()=>{},
        };
        let mut chunk = [0; 4097];
        match (&terminal.file).read(&mut chunk) {
            Ok(0) => return Ok(bytes),
            Ok(count) => {
                bytes.extend_from_slice(&chunk[..count]);
                if bytes.len() > 4096 {
                    return Err("secret exceeds its byte budget".into());
                }
                if let Some(end) = bytes.iter().position(|byte| *byte == b'\n') {
                    bytes.truncate(end + 1);
                    return Ok(bytes);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(error.into()),
        }
    }
}
#[cfg(not(unix))]
async fn terminal_input() -> Result<Vec<u8>> {
    Err("hidden terminal input is not qualified on this platform; use --stdin with a supported backend".into())
}
