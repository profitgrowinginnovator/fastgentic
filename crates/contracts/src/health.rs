//! Execution-store health payloads. Compatibility is decided by the consumer.
use serde::{Deserialize, Deserializer, Serialize, de::Error};

pub const HEALTH_CONTRACT_VERSION: u32 = 1;
pub const STATE_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreHealth {
    pub contract_version: u32,
    pub provider: String,
    pub version: String,
    pub schema: u32,
    pub health: HealthStatus,
    pub ready: bool,
}

impl StoreHealth {
    pub fn available(provider: String, version: String, schema: u32) -> Self {
        Self {
            contract_version: HEALTH_CONTRACT_VERSION,
            provider,
            version,
            schema,
            health: HealthStatus::Healthy,
            ready: true,
        }
    }

    pub fn compatible(&self) -> bool {
        self.contract_version == HEALTH_CONTRACT_VERSION && self.schema == STATE_SCHEMA_VERSION
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Legacy {
    sqlite: String,
    schema: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Unversioned {
    provider: String,
    version: String,
    schema: u32,
}

/// Only exact, known legacy shapes can omit version and readiness fields.
pub(crate) fn decode<'de, D: Deserializer<'de>>(decoder: D) -> Result<StoreHealth, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Wire {
        Current(StoreHealth),
        Generic(Unversioned),
        Legacy(Legacy),
    }
    let health = match Wire::deserialize(decoder)? {
        Wire::Current(report) => report,
        Wire::Generic(report) => {
            StoreHealth::available(report.provider, report.version, report.schema)
        }
        Wire::Legacy(report) => {
            StoreHealth::available("sqlite".into(), report.sqlite, report.schema)
        }
    };
    for label in [&health.provider, &health.version] {
        if label.trim().is_empty() || label.len() > 256 || label.chars().any(char::is_control) {
            return Err(D::Error::custom(
                "invalid execution-store identifier or version",
            ));
        }
    }
    if !health.compatible() {
        return Err(D::Error::custom("incompatible execution-store version"));
    }
    if health.ready && health.health == HealthStatus::Unhealthy {
        return Err(D::Error::custom(
            "unhealthy execution store cannot be ready",
        ));
    }
    Ok(health)
}
