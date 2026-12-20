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
    Transfer {},
    #[cfg(feature = "jetstream")]
    Publish {},
    #[cfg(feature = "jetstream")]
    Receive {},
    Step {},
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
    let mut journal = Journal::open(&config.database, &config.tenant, &config.subscription, key)?;
    let host = ResidentHost::load(&config.deployment)
        .await
        .map_err(|_| Error::Denied)?;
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
        let result = match command {
            Command::Install { body, signature } => {
                json!(journal.install(&read(&body, 16384)?, &read(&signature, 64)?)?)
            }
            Command::Webhook { body, signature } => {
                json!(journal.webhook(&read(&body, 12000)?, &read(&signature, 64)?)?)
            }
            Command::Emit { body, due_ms } => json!(
                journal
                    .emit(&host, identity, &read(&body, 12000)?, due_ms)
                    .await?
            ),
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
