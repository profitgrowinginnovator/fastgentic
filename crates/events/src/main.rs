//! Trusted local operator batch. One resident host and fixed service identity per run.
//! Never pass the operator configuration or batch through application input.
use ed25519_dalek::VerifyingKey;
use fastgentic_events::{Error, Journal, Result};
use fastgentic_host::ResidentHost;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    authorization: Option<fastgentic_policy::Profile>,
    tenant: String,
    subscription: String,
    public_key: String,
    database: PathBuf,
    deployment: PathBuf,
    identity: String,
    #[cfg(feature = "jetstream")]
    broker: Option<Connection>,
}
#[cfg(feature = "jetstream")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Connection {
    server: String,
    token_file: PathBuf,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Install {
        body: PathBuf,
        signature: PathBuf,
    },
    Emit {
        body: PathBuf,
        due_ms: Option<i64>,
    },
    Webhook {
        body: PathBuf,
        signature: PathBuf,
    },
    Tick {},
    ScheduleStatus {},
    ControlSchedule {
        revision: u64,
        generation: i64,
        control: fastgentic_events::Control,
    },
    Transfer {},
    #[cfg(feature = "jetstream")]
    Publish {},
    #[cfg(feature = "jetstream")]
    Receive {},
    Step {},
    Health {
        from_ms: i64,
        until_ms: i64,
        after: Option<String>,
        max_age_ms: i64,
    },
    DeliverySummary {
        from_ms: i64,
        until_ms: i64,
    },
    Deliveries {
        from_ms: i64,
        until_ms: i64,
        after: Option<String>,
    },
    Dead {
        after: i64,
    },
    Replay {
        id: String,
    },
    Emissions {
        after: i64,
    },
    Emission {
        id: String,
    },
    Forward {
        origin: String,
        id: String,
    },
}
fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|_| Error::Storage)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Storage)?;
    if bytes.len() > limit as usize {
        return Err(Error::Invalid);
    }
    Ok(bytes)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [profile, batch] = args.as_slice() else {
        return Err(Error::Invalid);
    };
    let config: Profile = serde_json::from_slice(&read(Path::new(profile), 16384)?)?;
    let commands: Vec<Command> = serde_json::from_slice(&read(Path::new(batch), 65536)?)?;
    if !(1..=256).contains(&commands.len()) {
        return Err(Error::Invalid);
    }
    let key = hex::decode(config.public_key).map_err(|_| Error::Invalid)?;
    let key = VerifyingKey::from_bytes(&key.try_into().map_err(|_| Error::Invalid)?)
        .map_err(|_| Error::Invalid)?;
    // The operator selects the floor independently from the batch profile.
    // Validate it before opening a journal (which may initialize storage).
    let floor = std::env::var_os("FASTGENTIC_POLICY_FLOOR").map(PathBuf::from);
    let governed = config.authorization.is_some();
    let host = match (config.authorization, floor) {
        (Some(profile), directory) => {
            let policy = if let Some(dir) = directory {
                let deployment = config
                    .deployment
                    .canonicalize()
                    .map_err(|_| Error::Denied)?;
                if !dir.is_absolute()
                    || !dir.symlink_metadata().is_ok_and(|m| m.is_dir())
                    || dir
                        .canonicalize()
                        .map_err(|_| Error::Denied)?
                        .starts_with(deployment.parent().ok_or(Error::Denied)?)
                {
                    return Err(Error::Denied);
                }
                profile.open_pinned(&dir)
            } else {
                profile.open()
            }
            .map_err(|_| Error::Denied)?;
            ResidentHost::load_governed(&config.deployment, None, policy).await
        }
        (None, Some(_)) => return Err(Error::Denied),
        (None, None) => ResidentHost::load(&config.deployment).await,
    }
    .map_err(|_| Error::Denied)?;
    let mut journal = Journal::open(&config.database, &config.tenant, &config.subscription, key)?;
    let identity = &config.identity;
    #[cfg(feature = "jetstream")]
    let broker = if let Some(c) = config.broker {
        let bytes = read(&c.token_file, 4096)?;
        let token = std::str::from_utf8(&bytes)
            .map_err(|_| Error::Denied)?
            .trim();
        if token.is_empty() || c.server.contains('@') {
            return Err(Error::Denied);
        }
        let client = async_nats::ConnectOptions::with_token(token.to_owned())
            .require_tls(true)
            .connect(c.server)
            .await
            .map_err(|_| Error::Transport)?;
        Some(fastgentic_events::jetstream::Broker::bind(client, &journal).await?)
    } else {
        None
    };
    for command in commands {
        if governed {
            let operation = match &command {
                Command::Install { .. } | Command::Webhook { .. } => "",
                Command::Transfer {} => "transfer",
                Command::Step {} => "step",
                #[cfg(feature = "jetstream")]
                Command::Publish {} => "publish",
                #[cfg(feature = "jetstream")]
                Command::Receive {} => "receive",
                _ => "",
            };
            if !operation.is_empty() {
                host.authorize_event(
                    identity,
                    &config.tenant,
                    &format!("events:{operation}:{}", config.subscription),
                )
                .await
                .map_err(|_| Error::Denied)?;
            }
        }
        let result = match command {
            Command::Install { body, signature } => {
                let data = read(&body, 16384)?;
                if governed {
                    host.authorize_event_data(
                        identity,
                        &config.tenant,
                        &format!("events:install:{}", config.subscription),
                        &data,
                    )
                    .await
                    .map_err(|_| Error::Denied)?;
                }
                json!(journal.install(&data, &read(&signature, 64)?)?)
            }
            Command::Webhook { body, signature } => {
                let data = read(&body, 12000)?;
                if governed {
                    host.authorize_event_data(
                        identity,
                        &config.tenant,
                        &format!("events:webhook:{}", config.subscription),
                        &data,
                    )
                    .await
                    .map_err(|_| Error::Denied)?;
                }
                json!(journal.webhook(&data, &read(&signature, 64)?)?)
            }
            Command::Emit { body, due_ms } => json!(
                journal
                    .emit(&host, identity, &read(&body, 12000)?, due_ms)
                    .await?
            ),
            Command::Health {
                from_ms,
                until_ms,
                after,
                max_age_ms,
            } => json!(
                journal
                    .health(
                        &host,
                        identity,
                        from_ms,
                        until_ms,
                        after.as_deref(),
                        max_age_ms
                    )
                    .await?
            ),
            Command::DeliverySummary { from_ms, until_ms } => json!(
                journal
                    .delivery_summary(&host, identity, from_ms, until_ms)
                    .await?
            ),
            Command::Deliveries {
                from_ms,
                until_ms,
                after,
            } => json!(
                journal
                    .deliveries(&host, identity, from_ms, until_ms, after.as_deref())
                    .await?
            ),
            Command::Tick {} => json!(journal.tick(&host, identity).await?),
            Command::ScheduleStatus {} => json!(journal.schedule_status(&host, identity).await?),
            Command::ControlSchedule {
                revision,
                generation,
                control,
            } => {
                journal
                    .control_schedule(&host, identity, revision, generation, control)
                    .await?;
                json!({"updated":true})
            }
            Command::Transfer {} => {
                #[cfg(feature = "jetstream")]
                if broker.is_some() {
                    return Err(Error::Denied);
                }
                json!(journal.transfer_local()?)
            }
            #[cfg(feature = "jetstream")]
            Command::Publish {} => json!(
                broker
                    .as_ref()
                    .ok_or(Error::Denied)?
                    .publish(&mut journal)
                    .await?
            ),
            #[cfg(feature = "jetstream")]
            Command::Receive {} => json!(
                broker
                    .as_ref()
                    .ok_or(Error::Denied)?
                    .receive(&mut journal)
                    .await?
            ),
            Command::Step {} => json!(journal.step(&host).await?),
            Command::Dead { after } => json!(journal.inspect_dead(&host, identity, after).await?),
            Command::Replay { id } => {
                journal.replay(&host, identity, &id).await?;
                Value::Bool(true)
            }
            Command::Emissions { after } => {
                json!(journal.emissions_after(&host, identity, after).await?)
            }
            Command::Emission { id } => json!(journal.emission(&host, identity, &id).await?),
            Command::Forward { origin, id } => {
                json!(journal.forward(&host, identity, &origin, &id).await?)
            }
        };
        println!("{result}");
    }
    Ok(())
}
