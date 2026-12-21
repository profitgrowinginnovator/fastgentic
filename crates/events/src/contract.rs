use super::*;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub specversion: String,
    pub id: String,
    pub source: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub subject: String,
    pub tenant: String,
    pub dataschema: String,
    pub time: String,
    pub correlation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub causation: Option<String>,
    #[serde(with = "serde_with::rust::maps_duplicate_key_is_error")]
    pub data: BTreeMap<String, Value>,
}
#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    Text,
    Integer,
    Boolean,
}
#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Output {
    pub kind: String,
    pub schema: String,
    /// Project only explicitly selected scalar fields of the committed receipt.
    #[serde(with = "serde_with::rust::maps_duplicate_key_is_error")]
    pub mapping: BTreeMap<String, String>,
}
#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub version: u32,
    pub tenant: String,
    pub subscription: String,
    pub revision: u64,
    pub source: String,
    pub kind: String,
    pub schema: String,
    pub emitter: String,
    #[serde(with = "serde_with::rust::maps_duplicate_key_is_error")]
    pub fields: BTreeMap<String, Field>,
    #[serde(with = "serde_with::rust::maps_duplicate_key_is_error")]
    pub filter: BTreeMap<String, Value>,
    #[serde(with = "serde_with::rust::maps_duplicate_key_is_error")]
    pub mapping: BTreeMap<String, String>,
    pub order_by: Option<String>,
    pub consumer: String,
    pub policy: String,
    pub route: String,
    pub contract: String,
    pub capability: String,
    pub digest: String,
    pub attempts: u32,
    pub retry_ms: u64,
    pub dead_letter: String,
    pub emit: Option<Output>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule: Option<Schedule>,
    pub webhook_public_key: Option<String>,
}
pub(super) fn identifier(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-@".contains(&b))
}
fn uri(s: &str) -> bool {
    if s.len() > 256
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-/:".contains(&b))
    {
        return false;
    }
    if let Some(urn) = s.strip_prefix("urn:") {
        return urn
            .split_once(':')
            .is_some_and(|(ns, id)| identifier(ns) && !id.is_empty() && !id.ends_with(':'));
    }
    s.strip_prefix("https://").is_some_and(|v| {
        v.split('/').next().is_some_and(|host| {
            host.split('.')
                .all(|l| !l.is_empty() && l.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'))
        })
    })
}
fn schema(s: &str) -> bool {
    uri(s)
        && s.rsplit([':', '/'])
            .next()
            .is_some_and(|n| n.parse::<u32>().is_ok_and(|v| v > 0))
}
fn scalar(v: &Value) -> bool {
    v.is_boolean() || v.is_i64() || v.as_str().is_some_and(|s| s.len() <= 2048)
}
pub(super) fn signature(key: &VerifyingKey, domain: &[u8], raw: &[u8], sig: &[u8]) -> Result<()> {
    if raw.len() > 16384 {
        return Err(Error::Invalid);
    }
    let signature = Signature::from_slice(sig).map_err(|_| Error::Denied)?;
    key.verify_strict(&[domain, raw].concat(), &signature)
        .map_err(|_| Error::Denied)
}
impl Plan {
    pub(super) fn verify(raw: &[u8], sig: &[u8], key: &VerifyingKey) -> Result<Self> {
        signature(key, b"fastgentic.subscription.v1\0", raw, sig)?;
        let p: Self = serde_json::from_slice(raw)?;
        if p.version != 1
            || p.revision == 0
            || p.revision > i64::MAX as u64
            || ![
                &p.tenant,
                &p.subscription,
                &p.kind,
                &p.emitter,
                &p.consumer,
                &p.policy,
                &p.route,
                &p.contract,
                &p.capability,
                &p.dead_letter,
            ]
            .iter()
            .all(|s| identifier(s))
            || !uri(&p.source)
            || !schema(&p.schema)
            || !digest(&p.digest)
            || !(1..=10).contains(&p.attempts)
            || !(1..=3600000).contains(&p.retry_ms)
            || p.fields.is_empty()
            || p.fields.len() > 32
            || !p.fields.keys().all(|s| identifier(s))
            || p.mapping.is_empty()
            || p.mapping.len() > 32
            || !p
                .mapping
                .iter()
                .all(|(k, v)| identifier(k) && p.fields.contains_key(v))
            || !p.filter.iter().all(|(k, v)| p.matches(k, v))
            || p.order_by
                .as_ref()
                .is_some_and(|k| !p.fields.contains_key(k))
            || p.emit.as_ref().is_some_and(|e| {
                !identifier(&e.kind)
                    || !schema(&e.schema)
                    || e.mapping.is_empty()
                    || e.mapping.len() > 32
                    || !e
                        .mapping
                        .iter()
                        .all(|(k, v)| identifier(k) && identifier(v))
            })
            || p.webhook_public_key.as_ref().is_some_and(|k| !digest(k))
        {
            return Err(Error::Invalid);
        }
        if let Some(schedule) = &p.schedule {
            schedule.validate(&p)?;
        }
        Ok(p)
    }
    fn matches(&self, k: &str, v: &Value) -> bool {
        scalar(v)
            && match self.fields.get(k) {
                Some(Field::Text) => v.is_string(),
                Some(Field::Integer) => v.is_i64(),
                Some(Field::Boolean) => v.is_boolean(),
                None => false,
            }
    }
    pub(super) fn input(&self, e: &Event) -> Result<String> {
        if e.tenant != self.tenant || e.source != self.source {
            return Err(Error::Denied);
        }
        if e.specversion != "1.0"
            || e.kind != self.kind
            || e.dataschema != self.schema
            || ![&e.id, &e.correlation, &e.subject]
                .iter()
                .all(|s| identifier(s))
            || e.causation.as_ref().is_some_and(|s| !identifier(s))
            || OffsetDateTime::parse(&e.time, &Rfc3339).is_err()
            || e.data.len() != self.fields.len()
            || !e.data.iter().all(|(k, v)| self.matches(k, v))
        {
            return Err(Error::Invalid);
        }
        if !self.filter.iter().all(|(k, v)| e.data.get(k) == Some(v)) {
            return Err(Error::Filtered);
        }
        let data: BTreeMap<_, _> = self.mapping.iter().map(|(k, v)| (k, &e.data[v])).collect();
        let input = serde_json::to_string(&data)?;
        if input.len() > 12000 {
            return Err(Error::Invalid);
        }
        Ok(input)
    }
    pub(super) fn follow_up(&self, key: &str, e: &Event, receipt: &Value) -> Result<Option<Event>> {
        let Some(spec) = &self.emit else {
            return Ok(None);
        };
        let result: Value =
            serde_json::from_str(receipt["output_json"].as_str().ok_or(Error::Invalid)?)?;
        let mut data = BTreeMap::new();
        for (dest, source) in &spec.mapping {
            let v = result
                .get(source)
                .filter(|v| scalar(v))
                .ok_or(Error::Invalid)?;
            data.insert(dest.clone(), v.clone());
        }
        let next = Event {
            specversion: "1.0".into(),
            id: key.into(),
            tenant: self.tenant.clone(),
            source: format!("urn:fastgentic:{}", self.subscription),
            kind: spec.kind.clone(),
            subject: e.subject.clone(),
            dataschema: spec.schema.clone(),
            time: OffsetDateTime::now_utc()
                .format(&Rfc3339)
                .map_err(|_| Error::Invalid)?,
            correlation: e.correlation.clone(),
            causation: Some(e.id.clone()),
            data,
        };
        if serde_json::to_vec(&next)?.len() > 12000 {
            return Err(Error::Invalid);
        }
        Ok(Some(next))
    }
}
