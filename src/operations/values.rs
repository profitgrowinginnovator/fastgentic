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
    /// Add an absent secret, reading its value from stdin with --stdin.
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
fn input(stdin: bool) -> Result<String> {
    if !stdin {
        return Err(
            "read the value with --stdin; secret values are never accepted as arguments".into(),
        );
    }
    let mut bytes = Vec::new();
    std::io::stdin().take(4097).read_to_end(&mut bytes)?;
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
pub(super) fn secret(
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
            (name, AdminOperation::Add, None, Some(input(*stdin)?))
        }
        SecretAction::Update {
            name,
            expected_version,
            stdin,
        } => (
            name,
            AdminOperation::Update,
            Some(*expected_version),
            Some(input(*stdin)?),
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
