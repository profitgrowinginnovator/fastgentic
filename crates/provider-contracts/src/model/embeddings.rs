//! Versioned embedding identity; vectors from incompatible profiles never mix.
use super::*;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EmbeddingPreprocessing {
    Utf8L2V1,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmbeddingSettings {
    pub revision: String,
    pub dimensions: u32,
    pub preprocessing: EmbeddingPreprocessing,
}
impl EmbeddingSettings {
    pub fn validate(&self) -> Result<(), ModelError> {
        identifier(&self.revision).map_err(|_| ModelError::InvalidProfile)?;
        if !(1..=4096).contains(&self.dimensions) {
            return Err(ModelError::InvalidProfile);
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmbeddingIdentity {
    pub schema_version: u32,
    pub provider: Provider,
    pub model: String,
    pub settings: EmbeddingSettings,
}
impl EmbeddingIdentity {
    pub fn validate(&self) -> Result<(), ModelError> {
        if self.schema_version != SCHEMA_VERSION
            || self.model.is_empty()
            || self.model.len() > 256
            || self.model.chars().any(char::is_control)
        {
            return Err(ModelError::InvalidProfile);
        }
        self.settings.validate()
    }
    pub fn digest(&self) -> Result<String, ModelError> {
        self.validate()?;
        Ok(hex::encode(Sha256::digest(
            serde_json::to_vec(self).map_err(|_| ModelError::InvalidProfile)?,
        )))
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EmbeddingOperation {
    Embed,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmbeddingRequest {
    pub schema_version: u32,
    pub operation: EmbeddingOperation,
    pub profile: String,
    pub identity: EmbeddingIdentity,
    pub inputs: Vec<String>,
}
impl EmbeddingRequest {
    pub fn validate(&self) -> Result<(), ModelError> {
        if self.schema_version != SCHEMA_VERSION
            || identifier(&self.profile).is_err()
            || self.inputs.is_empty()
            || self.inputs.len() > 16
            || self
                .inputs
                .iter()
                .any(|text| text.trim().is_empty() || text.len() > 8192)
            || self.inputs.iter().map(String::len).sum::<usize>() > 65536
            || self
                .inputs
                .len()
                .saturating_mul(self.identity.settings.dimensions as usize)
                > 32768
        {
            return Err(ModelError::InvalidRequest);
        }
        self.identity
            .validate()
            .map_err(|_| ModelError::InvalidRequest)
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterEmbeddingRequest {
    pub schema_version: u32,
    pub actor: String,
    pub scope: Scope,
    pub request: EmbeddingRequest,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmbeddingResult {
    pub schema_version: u32,
    pub profile: String,
    pub scope: Scope,
    pub identity: EmbeddingIdentity,
    #[serde(deserialize_with = "deserialize_vectors")]
    pub vectors: Vec<Vec<f32>>,
    pub usage: Usage,
}
// Internally tagged enums buffer JSON numbers before deserializing fields.
// With arbitrary_precision enabled, deserialize through Value to preserve the
// number representation rather than treating its private map as a float.
fn deserialize_vectors<'de, D>(deserializer: D) -> Result<Vec<Vec<f32>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let rows = value
        .as_array()
        .ok_or_else(|| serde::de::Error::custom("invalid vectors"))?;
    rows.iter()
        .map(|row| {
            row.as_array()
                .ok_or_else(|| serde::de::Error::custom("invalid vector"))?
                .iter()
                .map(|number| {
                    number
                        .as_f64()
                        .filter(|number| number.is_finite() && number.abs() <= f64::from(f32::MAX))
                        .map(|number| number as f32)
                        .ok_or_else(|| serde::de::Error::custom("invalid vector element"))
                })
                .collect()
        })
        .collect()
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum EmbeddingReply {
    Completed {
        result: EmbeddingResult,
    },
    ReindexRequired {
        expected: EmbeddingIdentity,
        current: EmbeddingIdentity,
    },
    Rejected {
        code: ModelError,
    },
    UnknownEffect {
        code: ModelError,
    },
    InvalidOutput {
        usage: Usage,
    },
}
impl Profile {
    pub fn embedding_identity(&self) -> Result<EmbeddingIdentity, ModelError> {
        let settings = self
            .embedding
            .as_ref()
            .ok_or(ModelError::UnsupportedCapability)?;
        let identity = EmbeddingIdentity {
            schema_version: SCHEMA_VERSION,
            provider: self.provider,
            model: self.model.clone(),
            settings: settings.clone(),
        };
        identity.validate()?;
        Ok(identity)
    }
    pub fn authorize_embedding(
        &self,
        grant: &Grant,
        actor: &str,
        scope: &Scope,
        request: &EmbeddingRequest,
    ) -> Result<(), ModelError> {
        self.authorize(grant, actor, scope, Capability::Embeddings)?;
        if request.profile != self.name {
            return Err(ModelError::InvalidRequest);
        }
        request.validate()?;
        self.embedding_identity()?;
        Ok(())
    }
}

impl EmbeddingReply {
    pub fn validate(&self, scope: &Scope, request: &EmbeddingRequest) -> Result<(), ModelError> {
        match self {
            Self::Completed { result } => {
                if result.schema_version != SCHEMA_VERSION
                    || result.profile != request.profile
                    || result.scope != *scope
                    || result.identity != request.identity
                    || result.vectors.len() != request.inputs.len()
                {
                    return Err(ModelError::InvalidRequest);
                }
                result.identity.validate()?;
                for vector in &result.vectors {
                    if vector.len() != result.identity.settings.dimensions as usize
                        || vector.iter().any(|value| !value.is_finite())
                    {
                        return Err(ModelError::InvalidRequest);
                    }
                    let norm = vector
                        .iter()
                        .map(|value| f64::from(*value).powi(2))
                        .sum::<f64>();
                    if (norm - 1.0).abs() > 0.001 {
                        return Err(ModelError::InvalidRequest);
                    }
                }
            }
            Self::ReindexRequired { expected, current } => {
                if expected != &request.identity || expected == current {
                    return Err(ModelError::InvalidRequest);
                }
                expected.validate()?;
                current.validate()?;
            }
            Self::Rejected { .. } | Self::UnknownEffect { .. } | Self::InvalidOutput { .. } => {}
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn identity() -> EmbeddingIdentity {
        EmbeddingIdentity {
            schema_version: 1,
            provider: Provider::Ollama,
            model: "model-one".into(),
            settings: EmbeddingSettings {
                revision: "r1".into(),
                dimensions: 3,
                preprocessing: EmbeddingPreprocessing::Utf8L2V1,
            },
        }
    }
    #[test]
    fn model_revision_dimension_and_preprocessing_are_versioned_index_identity() {
        let first = identity();
        let digest = first.digest().unwrap();
        let mut changed = first.clone();
        changed.model = "model-two".into();
        assert_ne!(changed.digest().unwrap(), digest);
        changed = first.clone();
        changed.settings.dimensions = 4;
        assert_ne!(changed.digest().unwrap(), digest);
        changed = first.clone();
        changed.settings.revision = "r2".into();
        assert_ne!(changed.digest().unwrap(), digest);
        let mut encoded = serde_json::to_value(first).unwrap();
        encoded["settings"]["preprocessing"] = "unqualified-normalization".into();
        assert!(serde_json::from_value::<EmbeddingIdentity>(encoded).is_err());
    }
    #[test]
    fn vector_validation_rejects_cross_scope_dimension_and_zero_or_nonfinite_data() {
        let scope = Scope {
            project: "p".into(),
            environment: "test".into(),
            application: "a".into(),
            tenant: "t".into(),
        };
        let request = EmbeddingRequest {
            schema_version: 1,
            operation: EmbeddingOperation::Embed,
            profile: "review".into(),
            identity: identity(),
            inputs: vec!["document".into()],
        };
        let result = EmbeddingResult {
            schema_version: 1,
            profile: "review".into(),
            scope: scope.clone(),
            identity: identity(),
            vectors: vec![vec![1., 0., 0.]],
            usage: Usage {
                input_tokens: None,
                output_tokens: None,
            },
        };
        assert!(
            EmbeddingReply::Completed {
                result: result.clone()
            }
            .validate(&scope, &request)
            .is_ok()
        );
        let reply = EmbeddingReply::Completed {
            result: result.clone(),
        };
        let bytes = serde_json::to_vec(&reply).unwrap();
        let decoded: EmbeddingReply = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(decoded, reply);
        let mut changed = result.clone();
        changed.scope.tenant = "foreign".into();
        assert!(
            EmbeddingReply::Completed { result: changed }
                .validate(&scope, &request)
                .is_err()
        );
        for vector in [
            vec![1., 0.],
            vec![0., 0., 0.],
            vec![f32::NAN, 0., 0.],
            vec![f32::INFINITY, 0., 0.],
        ] {
            let mut changed = result.clone();
            changed.vectors = vec![vector];
            assert!(
                EmbeddingReply::Completed { result: changed }
                    .validate(&scope, &request)
                    .is_err()
            );
        }
    }
}
