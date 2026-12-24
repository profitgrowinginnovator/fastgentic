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
impl ScopeOptions {
    pub(super) fn local_demo(root: &Path, scope: &Scope) -> Result<Self> {
        if scope.environment != "local" {
            return Err("demo setup requires a local scope".into());
        }
        scope.validate()?;
        Ok(Self {
            project_root: root.into(),
            project: scope.project.clone(),
            application: scope.application.clone(),
            tenant: scope.tenant.clone(),
            local_development: true,
        })
    }
}
#[derive(Subcommand, Serialize)]
pub(crate) enum SecretAction {
    /// Add an absent secret using a hidden terminal prompt or --stdin.
    Add {
        name: String,
        #[arg(long)]
        stdin: bool,
        /// Read the one explicitly mapped FASTGENTIC_SECRET_INPUT in a trusted GitHub Actions step.
        #[arg(long, conflicts_with = "stdin")]
        from_github_actions: bool,
    },
    /// Update exactly the current version, including restoring a tombstone.
    Update {
        name: String,
        #[arg(long)]
        expected_version: u64,
        #[arg(long)]
        stdin: bool,
        /// Read the one explicitly mapped FASTGENTIC_SECRET_INPUT in a trusted GitHub Actions step.
        #[arg(long, conflicts_with = "stdin")]
        from_github_actions: bool,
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

#[derive(Clone, Copy, clap::ValueEnum, Serialize)]
pub(crate) enum ConfigLayer {
    Platform,
    Environment,
    Application,
    TenantApplication,
}
#[derive(Subcommand, Serialize)]
pub(crate) enum ConfigAction {
    Add {
        key: String,
        #[arg(long)]
        value_json: String,
    },
    Update {
        key: String,
        #[arg(long)]
        value_json: String,
        #[arg(long)]
        expected_version: u64,
    },
    Remove {
        key: String,
        #[arg(long)]
        expected_version: u64,
    },
    /// Resolve precedence and show the selected source/version.
    Get { key: String },
    /// List records only in the explicitly selected layer.
    List,
}

fn selected_scope(options: &ScopeOptions, environment: Option<&str>) -> Result<Scope> {
    if !options.local_development {
        return Err("local value storage requires --local-development".into());
    }
    let project_config = options.project_root.join("fastgentic.json");
    let config = if project_config.try_exists()? {
        read(project_config)?
    } else {
        json!({})
    };
    Ok(Scope {
        project: options.project.clone(),
        environment: environment
            .or(config["environment"].as_str())
            .unwrap_or("local")
            .into(),
        application: options.application.clone(),
        tenant: options.tenant.clone(),
    })
}

fn configuration_value(value: &str) -> Result<Value> {
    if value.len() > 65536 {
        return Err("configuration value exceeds its byte budget".into());
    }
    Ok(serde_json::from_str(value)?)
}

pub(super) fn configuration(
    options: &ScopeOptions,
    layer: ConfigLayer,
    action: &ConfigAction,
    environment: Option<&str>,
) -> Result<Value> {
    use fastgentic_local_values::config::LocalConfiguration;
    use fastgentic_provider_contracts::{
        ConfigScope, RuntimeConfigGrant,
        config_admin::{Change, Grant, Mutation, Operation},
    };
    let scope = selected_scope(options, environment)?;
    let selected = match layer {
        ConfigLayer::Platform => ConfigScope::Platform {
            project: scope.project.clone(),
        },
        ConfigLayer::Environment => ConfigScope::Environment {
            project: scope.project.clone(),
            environment: scope.environment.clone(),
        },
        ConfigLayer::Application => ConfigScope::Application {
            project: scope.project.clone(),
            environment: scope.environment.clone(),
            application: scope.application.clone(),
        },
        ConfigLayer::TenantApplication => ConfigScope::TenantApplication {
            project: scope.project.clone(),
            environment: scope.environment.clone(),
            application: scope.application.clone(),
            tenant: scope.tenant.clone(),
        },
    };
    let store = LocalConfiguration::open_development(&options.project_root, scope.clone())?;
    if !store.ignored_by_local_rule() {
        eprintln!(
            "Existing .gitignore rules do not protect the local value directory; exclude it before committing project files."
        );
    }
    if let ConfigAction::Get { key } = action {
        let grant = RuntimeConfigGrant {
            scope: scope.clone(),
            allowed_keys: [key.clone()].into(),
        };
        return Ok(
            json!({"schema_version":1,"scope":scope,"resolution":store.resolve(&grant,key)?}),
        );
    }
    if matches!(action, ConfigAction::List) {
        return Ok(
            json!({"schema_version":1,"scope":selected,"records":store.operator_list(&selected)?}),
        );
    }
    let (key, expected, change, operation) = match action {
        ConfigAction::Add { key, value_json } => (
            key,
            None,
            Change::Add {
                value: configuration_value(value_json)?,
            },
            Operation::Add,
        ),
        ConfigAction::Update {
            key,
            value_json,
            expected_version,
        } => (
            key,
            Some(*expected_version),
            Change::Update {
                value: configuration_value(value_json)?,
            },
            Operation::Update,
        ),
        ConfigAction::Remove {
            key,
            expected_version,
        } => (
            key,
            Some(*expected_version),
            Change::Remove,
            Operation::Remove,
        ),
        ConfigAction::Get { .. } | ConfigAction::List => unreachable!(),
    };
    let grant = Grant {
        actor: "local-operator".into(),
        scope: selected.clone(),
        keys: [key.clone()].into(),
        operations: [operation].into(),
    };
    let mutation = Mutation {
        schema_version: 1,
        scope: selected,
        key: key.clone(),
        expected_version: expected,
        change,
    };
    Ok(json!({"schema_version":1,"record":store.mutate(&grant,"local-operator",&mutation)?}))
}
fn github_input(read: impl Fn(&str) -> Option<String>) -> Result<String> {
    if read("GITHUB_ACTIONS").as_deref() != Some("true")
        || !matches!(
            read("GITHUB_EVENT_NAME").as_deref(),
            Some("push" | "workflow_dispatch")
        )
        || read("GITHUB_REF").as_deref() != Some("refs/heads/main")
    {
        return Err("GitHub secret input requires a trusted push or dispatch on main".into());
    }
    read("FASTGENTIC_SECRET_INPUT")
        .filter(|value| !value.is_empty() && value.len() <= 4096 && !value.contains('\0'))
        .ok_or_else(|| "missing or invalid GitHub secret input".into())
}

pub(super) async fn input(stdin: bool, github: bool) -> Result<String> {
    if github {
        return github_input(|name| std::env::var(name).ok());
    }
    let bytes = if stdin {
        let mut bytes = Vec::new();
        std::io::stdin().take(4097).read_to_end(&mut bytes)?;
        bytes
    } else {
        terminal_input(None).await?
    };
    decode_input(bytes)
}

pub(super) async fn prompt_secret(prompt: &str) -> Result<Option<String>> {
    let bytes = terminal_input(Some(prompt)).await?;
    if bytes == b"\n" || bytes == b"\r\n" {
        return Ok(None);
    }
    decode_input(bytes).map(Some)
}

fn decode_input(mut bytes: Vec<u8>) -> Result<String> {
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
    let scope = selected_scope(options, environment)?;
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
        SecretAction::Add {
            name,
            stdin,
            from_github_actions,
        } => (
            name,
            AdminOperation::Add,
            None,
            Some(input(*stdin, *from_github_actions).await?),
        ),
        SecretAction::Update {
            name,
            expected_version,
            stdin,
            from_github_actions,
        } => (
            name,
            AdminOperation::Update,
            Some(*expected_version),
            Some(input(*stdin, *from_github_actions).await?),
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
async fn terminal_input(prompt: Option<&str>) -> Result<Vec<u8>> {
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
    // Keep the field description on the controlling terminal after echo is off.
    if let Some(prompt) = prompt {
        writeln!(&terminal.file, "{prompt}")?;
    }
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
async fn terminal_input(_prompt: Option<&str>) -> Result<Vec<u8>> {
    Err("hidden terminal input is not qualified on this platform; use --stdin with a supported backend".into())
}

#[test]
fn github_input_reads_only_the_explicit_mapping_after_context_checks() {
    for (event, reference, value, valid) in [
        ("push", "refs/heads/main", "test-one", true),
        ("workflow_dispatch", "refs/heads/main", "test-two", true),
        (
            "pull_request_target",
            "refs/heads/main",
            "test-three",
            false,
        ),
        ("pull_request", "refs/heads/main", "test-three", false),
        ("push", "refs/heads/topic", "test-four", false),
        ("push", "refs/heads/main", "", false),
        ("push", "refs/heads/main", &"X".repeat(4097), false),
    ] {
        let result = github_input(|name| {
            Some(
                match name {
                    "GITHUB_ACTIONS" => "true",
                    "GITHUB_REF" => reference,
                    "GITHUB_EVENT_NAME" => event,
                    "FASTGENTIC_SECRET_INPUT" => value,
                    _ => panic!("unexpected environment lookup"),
                }
                .to_owned(),
            )
        });
        assert_eq!(result.is_ok(), valid);
        if let Err(error) = result {
            assert!(!error.to_string().contains("test-"));
        }
    }
    assert!(github_input(|_| None).is_err());
}
