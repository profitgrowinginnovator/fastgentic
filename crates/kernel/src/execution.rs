//! Generic Execution lifecycle and typed execution-store provider calls.
use crate::{
    Kernel, Principal,
    contracts::{ErrorCode, StepResult},
};
use fastgentic_contracts::execution::{Request, Response};
use tokio_util::sync::CancellationToken;
#[derive(Clone)]
pub struct ExecutionStoreBinding {
    pub route: String,
    pub contract: String,
    pub principal: Principal,
}
impl Kernel {
    /// Deployment activation verifies wire/schema compatibility and current readiness.
    pub async fn require_ready_store(
        &self,
        binding: &ExecutionStoreBinding,
    ) -> Result<(), ErrorCode> {
        match self.store_request(binding, &Request::Health).await? {
            Response::Health(report) if report.ready => Ok(()),
            Response::Health(_) => Err(ErrorCode::Unavailable),
            _ => Err(ErrorCode::Incompatible),
        }
    }
    pub async fn store_request(
        &self,
        binding: &ExecutionStoreBinding,
        request: &Request,
    ) -> Result<Response, ErrorCode> {
        let input = serde_json::to_vec(request).map_err(|_| ErrorCode::InvalidInput)?;
        match self
            .invoke(
                binding.principal.clone(),
                binding.route.clone(),
                binding.contract.clone(),
                "state-provider".into(),
                input,
                CancellationToken::new(),
            )
            .await
        {
            StepResult::Completed(value) => {
                let response: Response =
                    serde_json::from_slice(&value).map_err(|_| ErrorCode::Incompatible)?;
                if !response.answers(request, &binding.principal.tenant) {
                    return Err(ErrorCode::Incompatible);
                }
                if let Response::Execution(record) = &response {
                    self.correlate(record);
                    let op = match request {
                        Request::Create { .. } => "created",
                        Request::Spawn { .. } => "delegated",
                        Request::Deliver { .. } => "event-delivered",
                        Request::Commit { .. } => "transition",
                        Request::Claim { .. } => "claimed",
                        Request::Reconcile { .. } => "effect-reconciled",
                        Request::Cancel { .. } | Request::CancelOwned { .. } => "cancelled",
                        _ => return Ok(response),
                    };
                    self.record_transition(record, op);
                }
                Ok(response)
            }
            StepResult::Failed(failure) => Err(failure.code),
            _ => Err(ErrorCode::Incompatible),
        }
    }
}

use crate::runtime::now;
use fastgentic_contracts::execution::{Effect, Execution, Outcome};
#[derive(Clone)]
pub(crate) struct Journal {
    binding: ExecutionStoreBinding,
    id: String,
    owner: String,
    fence: u64,
    attempt: u32,
    namespace: String,
    trace: String,
}
impl Journal {
    pub(crate) fn child(&self, effect: &str) -> Self {
        let namespace = crate::artifact::digest(
            &serde_json::to_vec(&(&self.namespace, effect)).expect("serializable effect path"),
        );
        Self {
            namespace,
            ..self.clone()
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn spawn(
        &self,
        kernel: &Kernel,
        context: crate::contracts::Context,
        target: String,
        contract: String,
        input: Vec<u8>,
        scopes: Vec<String>,
        effect: String,
        origin_digest: &str,
    ) -> Result<String, ErrorCode> {
        if effect.is_empty() || effect.len() > 128 || scopes.len() > 128 || input.len() > 12_000 {
            return Err(ErrorCode::InvalidInput);
        }
        if !context.scopes.contains(&format!("delegate:{target}")) || target == self.binding.route {
            return Err(ErrorCode::Denied);
        }
        let principal = Principal {
            tenant: context.tenant,
            actor: context.actor,
            scopes: context.scopes.into_iter().collect(),
        };
        let manifest = kernel
            .delegated_application_manifest(&principal, &target, &contract, origin_digest)
            .await?;
        let invoke = format!("invoke:{target}");
        let mut grants = std::collections::BTreeSet::from([invoke]);
        for scope in scopes {
            if !principal.scopes.contains(&scope) || !manifest.max_grants.contains(&scope) {
                return Err(ErrorCode::Denied);
            }
            grants.insert(scope);
        }
        let key = serde_json::to_vec(&(&self.id, &self.namespace, self.attempt, effect))
            .map_err(|_| ErrorCode::Internal)?;
        let id = format!("child-{}", crate::artifact::digest(&key));
        kernel.authorize(
            &principal.tenant,
            &principal.actor,
            "delegate",
            &target,
            origin_digest,
            &id,
            &serde_json::to_vec(&(&manifest.sha256, &grants, crate::artifact::digest(&input)))
                .map_err(|_| ErrorCode::Internal)?,
        )?;
        let execution = fastgentic_contracts::execution::NewExecution {
            state_schema_version: fastgentic_contracts::health::STATE_SCHEMA_VERSION,
            trace_id: context.trace,
            id: id.clone(),
            application_digest: manifest.sha256,
            route: target,
            contract,
            capability: manifest.capability,
            actor: principal.actor,
            policy_ref: String::new(),
            input_json: String::from_utf8(input).map_err(|_| ErrorCode::InvalidInput)?,
            parent: Some(self.id.clone()),
            conversation: None,
            deadline: None,
            delegated_scopes: Some(grants),
            max_attempts: 1,
            retry_delay_ms: 0,
        };
        let response = kernel
            .store_request(
                &self.binding,
                &Request::Spawn {
                    execution,
                    owner: self.owner.clone(),
                    fence: self.fence,
                },
            )
            .await?;
        match response {
            Response::Execution(record) if record.id == id => {
                #[cfg(feature = "crash-probe")]
                probe("after-child-create");
                Ok(id)
            }
            _ => Err(ErrorCode::Incompatible),
        }
    }
    pub(crate) async fn dispatch(
        &self,
        kernel: &Kernel,
        effect: String,
        target: String,
        contract: String,
        input: Vec<u8>,
        action: impl Future<Output = StepResult> + Send,
    ) -> StepResult {
        if target == self.binding.route {
            return StepResult::failed(ErrorCode::Denied);
        }
        let effect_id = if self.namespace.is_empty() {
            format!("{}:{}", self.attempt, effect)
        } else {
            format!("nested:{}:{}:{}", self.attempt, self.namespace, effect)
        };
        let digest = crate::artifact::digest(
            &serde_json::to_vec(&(target.as_str(), contract, input))
                .expect("serializable invocation"),
        );
        #[cfg(feature = "crash-probe")]
        let probe_target =
            std::env::var("FASTGENTIC_TEST_CRASH_TARGET").map_or(true, |route| route == target);
        let report = |operation| {
            kernel.record_effect(
                &self.binding.principal.tenant,
                &self.trace,
                &self.id,
                &target,
                operation,
            )
        };
        let intent = Request::EffectIntent {
            id: self.id.clone(),
            owner: self.owner.clone(),
            fence: self.fence,
            now: now(),
            effect_id: effect_id.clone(),
            target: target.clone(),
            input_digest: digest,
        };
        #[cfg(feature = "crash-probe")]
        probe("before-intent");
        match kernel.store_request(&self.binding, &intent).await {
            Ok(Response::Effect(Effect::New)) => report("effect-intent"),
            Ok(Response::Effect(Effect::Receipt { result_json })) => {
                report("effect-replay");
                return serde_json::from_str::<StepResult>(&result_json)
                    .ok()
                    .filter(StepResult::valid_wire_result)
                    .unwrap_or_else(|| StepResult::failed(ErrorCode::Incompatible));
            }
            Ok(Response::Effect(Effect::Unknown)) => {
                return StepResult::failed(ErrorCode::UnknownEffect);
            }
            Err(code) => return StepResult::failed(code),
            _ => return StepResult::failed(ErrorCode::Incompatible),
        }
        #[cfg(feature = "crash-probe")]
        probe("after-intent");
        let result = action.await;
        #[cfg(feature = "crash-probe")]
        if probe_target {
            probe("after-effect");
        }
        if matches!(&result, StepResult::Failed(_)) {
            let _ = kernel
                .store_request(
                    &self.binding,
                    &Request::EffectUnknown {
                        id: self.id.clone(),
                        effect_id,
                    },
                )
                .await;
            return StepResult::failed(ErrorCode::UnknownEffect);
        }
        let receipt = Request::EffectReceipt {
            id: self.id.clone(),
            owner: self.owner.clone(),
            fence: self.fence,
            now: now(),
            effect_id,
            result_json: serde_json::to_string(&result).expect("serializable result"),
        };
        match kernel.store_request(&self.binding, &receipt).await {
            Ok(Response::Ack) => {
                #[cfg(feature = "crash-probe")]
                if probe_target {
                    probe("after-receipt");
                }
                report("effect-receipt");
                result
            }
            _ => StepResult::failed(ErrorCode::UnknownEffect),
        }
    }
}
fn execution(response: Response) -> Result<Execution, ErrorCode> {
    if let Response::Execution(record) = response {
        Ok(*record)
    } else {
        Err(ErrorCode::Incompatible)
    }
}
impl Kernel {
    /// Create a root execution using the currently authorized signed release.
    #[allow(clippy::too_many_arguments)]
    pub async fn start_execution(
        &self,
        binding: &ExecutionStoreBinding,
        principal: &Principal,
        id: String,
        route: String,
        contract: String,
        input_json: String,
        policy_ref: String,
    ) -> Result<Execution, ErrorCode> {
        if binding.principal.tenant != principal.tenant {
            return Err(ErrorCode::Denied);
        }
        let manifest = self
            .application_manifest(principal, &route, &contract)
            .await?;
        self.create_execution(
            binding, principal, id, route, contract, input_json, policy_ref, manifest,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start_pinned_execution(
        &self,
        binding: &ExecutionStoreBinding,
        principal: &Principal,
        id: String,
        route: String,
        contract: String,
        digest: &str,
        capability: &str,
        input: String,
        policy_ref: String,
    ) -> Result<Execution, ErrorCode> {
        if binding.principal.tenant != principal.tenant {
            return Err(ErrorCode::Denied);
        }
        let manifest = self
            .application_manifest(principal, &route, &contract)
            .await?;
        if manifest.sha256 != digest || manifest.capability != capability {
            return Err(ErrorCode::Incompatible);
        }
        self.create_execution(
            binding, principal, id, route, contract, input, policy_ref, manifest,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn create_execution(
        &self,
        binding: &ExecutionStoreBinding,
        principal: &Principal,
        id: String,
        route: String,
        contract: String,
        input_json: String,
        policy_ref: String,
        manifest: crate::artifact::Manifest,
    ) -> Result<Execution, ErrorCode> {
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "create",
            &route,
            &manifest.sha256,
            &id,
            input_json.as_bytes(),
        )?;
        let new = fastgentic_contracts::execution::NewExecution {
            state_schema_version: fastgentic_contracts::health::STATE_SCHEMA_VERSION,
            trace_id: id.clone(),
            id,
            application_digest: manifest.sha256,
            route,
            contract,
            capability: manifest.capability,
            actor: principal.actor.clone(),
            policy_ref,
            input_json,
            parent: None,
            conversation: None,
            delegated_scopes: None,
            deadline: None,
            max_attempts: 1,
            retry_delay_ms: 0,
        };
        execution(
            self.store_request(binding, &Request::Create { execution: new })
                .await?,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn start_conversation_turn(
        &self,
        binding: &ExecutionStoreBinding,
        principal: &Principal,
        conversation: &str,
        route: &str,
        contract: &str,
        id: String,
        input_json: String,
    ) -> Result<Execution, ErrorCode> {
        let (anchor, definition) = self
            .export_execution_definition(binding, principal.clone(), conversation)
            .await?;
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "turn",
            route,
            &anchor.application_digest,
            &id,
            input_json.as_bytes(),
        )?;
        let definition: serde_json::Value =
            serde_json::from_slice(&definition).map_err(|_| ErrorCode::Incompatible)?;
        if anchor.parent.is_some()
            || anchor.conversation.is_some()
            || anchor.route != route
            || anchor.contract != contract
            || definition["conversations"][&anchor.capability]["scope"]
                .as_str()
                .is_none_or(|scope| {
                    !scope.starts_with("conversation:") || !principal.scopes.contains(scope)
                })
        {
            return Err(ErrorCode::Denied);
        }
        let new = fastgentic_contracts::execution::NewExecution {
            state_schema_version: fastgentic_contracts::health::STATE_SCHEMA_VERSION,
            trace_id: id.clone(),
            id,
            application_digest: anchor.application_digest,
            route: anchor.route,
            contract: anchor.contract,
            capability: anchor.capability,
            actor: principal.actor.clone(),
            policy_ref: anchor.policy_ref,
            input_json,
            parent: None,
            conversation: Some(anchor.id),
            delegated_scopes: None,
            deadline: None,
            max_attempts: 1,
            retry_delay_ms: 0,
        };
        execution(
            self.store_request(binding, &Request::Create { execution: new })
                .await?,
        )
    }

    async fn has_pending_effects(
        &self,
        binding: &ExecutionStoreBinding,
        id: &str,
    ) -> Result<bool, ErrorCode> {
        match self
            .store_request(binding, &Request::PendingEffects { id: id.into() })
            .await?
        {
            Response::PendingEffects(entries) => Ok(!entries.is_empty()),
            _ => Err(ErrorCode::Incompatible),
        }
    }
    /// Read an execution through the same actor and route policy as resuming it.
    pub async fn execution_status(
        &self,
        binding: &ExecutionStoreBinding,
        principal: &Principal,
        id: &str,
    ) -> Result<Execution, ErrorCode> {
        if binding.principal.tenant != principal.tenant {
            return Err(ErrorCode::Denied);
        }
        let record = execution(
            self.store_request(binding, &Request::Get { id: id.into() })
                .await?,
        )?;
        if record.actor != principal.actor
            || !principal
                .scopes
                .contains(&format!("invoke:{}", record.route))
        {
            return Err(ErrorCode::Denied);
        }
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "read",
            &record.route,
            &record.application_digest,
            id,
            &[],
        )?;
        Ok(record)
    }

    pub async fn drive_step(
        &self,
        binding: &ExecutionStoreBinding,
        principal: Principal,
        id: String,
        owner: String,
        cancel: CancellationToken,
    ) -> Result<Execution, ErrorCode> {
        self.drive_step_at_revision(binding, principal, id, owner, cancel, None)
            .await
    }

    pub async fn drive_step_at_revision(
        &self,
        binding: &ExecutionStoreBinding,
        principal: Principal,
        id: String,
        owner: String,
        cancel: CancellationToken,
        expected_revision: Option<u64>,
    ) -> Result<Execution, ErrorCode> {
        let record = self.execution_status(binding, &principal, &id).await?;
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "resume",
            &record.route,
            &record.application_digest,
            &id,
            record.next_input_json.as_bytes(),
        )?;
        if expected_revision.is_some_and(|revision| revision != record.revision) {
            return Err(ErrorCode::InvalidInput);
        }
        // An operator must explicitly migrate legacy child authority before any
        // transition consumes its lease or changes its durable state.
        if record.parent.is_some() && record.delegated_scopes.is_none() {
            return Err(ErrorCode::Incompatible);
        }
        let record = execution(
            self.store_request(
                binding,
                &Request::Claim {
                    id: id.clone(),
                    revision: record.revision,
                    owner: owner.clone(),
                    now: now(),
                    lease_ms: self.execution_lease_ms(),
                },
            )
            .await?,
        )?;
        let journal = Journal {
            binding: binding.clone(),
            id: id.clone(),
            owner: owner.clone(),
            fence: record.fence,
            attempt: record.attempt,
            namespace: String::new(),
            trace: record.trace_id.clone(),
        };
        let result = if self.has_pending_effects(binding, &id).await? {
            StepResult::failed(ErrorCode::UnknownEffect)
        } else {
            self.resume_step(principal, &record, journal, cancel).await
        };
        let outcome = if self.has_pending_effects(binding, &id).await? {
            Outcome::Reconciliation
        } else {
            match result {
                StepResult::Completed(bytes) => Outcome::Completed {
                    output_json: String::from_utf8(bytes).map_err(|_| ErrorCode::Incompatible)?,
                },
                StepResult::Waiting(wait) => Outcome::Waiting {
                    checkpoint_hex: Some(hex::encode(wait.checkpoint)),
                    subscription: wait.subscription,
                    deadline: wait.deadline_unix_ms,
                },
                StepResult::Runnable(bytes) => Outcome::Runnable {
                    checkpoint_hex: Some(hex::encode(bytes)),
                },
                StepResult::Failed(f) if f.code == ErrorCode::Cancelled => Outcome::Cancelled,
                StepResult::Failed(f) if f.retryable && record.attempt < record.max_attempts => {
                    Outcome::Retry {
                        checkpoint_hex: record.checkpoint_hex,
                        due: now().saturating_add(record.retry_delay_ms),
                    }
                }
                StepResult::Failed(f) => Outcome::Failed {
                    code: serde_json::to_value(f.code)
                        .unwrap()
                        .as_str()
                        .unwrap()
                        .into(),
                },
            }
        };
        let committed = execution(
            self.store_request(
                binding,
                &Request::Commit {
                    id,
                    owner,
                    fence: record.fence,
                    revision: record.revision,
                    now: now(),
                    outcome,
                },
            )
            .await?,
        )?;
        #[cfg(feature = "crash-probe")]
        probe("after-checkpoint");
        Ok(committed)
    }
}
#[cfg(feature = "crash-probe")]
fn probe(stage: &str) {
    use std::io::Write;
    if std::env::var("FASTGENTIC_TEST_CRASH_STAGE").as_deref() == Ok(stage) {
        println!("CRASH_PROBE {stage}");
        std::io::stdout().flush().expect("probe output");
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}

impl Kernel {
    pub async fn cancel_execution(
        &self,
        binding: &ExecutionStoreBinding,
        principal: &Principal,
        id: String,
        revision: u64,
    ) -> Result<Execution, ErrorCode> {
        if principal.tenant != binding.principal.tenant {
            return Err(ErrorCode::Denied);
        }
        let record = execution(
            self.store_request(binding, &Request::Get { id: id.clone() })
                .await?,
        )?;
        if record.actor != principal.actor
            || !principal
                .scopes
                .contains(&format!("cancel:{}", record.route))
        {
            return Err(ErrorCode::Denied);
        }
        self.authorize(
            &principal.tenant,
            &principal.actor,
            "cancel",
            &record.route,
            &record.application_digest,
            &id,
            &serde_json::to_vec(&&revision).map_err(|_| ErrorCode::Internal)?,
        )?;
        execution(
            self.store_request(
                binding,
                &Request::CancelOwned {
                    id,
                    actor: principal.actor.clone(),
                    revision,
                },
            )
            .await?,
        )
    }
    /// Deliver an external event on behalf of the authenticated adapter.
    #[allow(clippy::too_many_arguments)]
    pub async fn deliver_event(
        &self,
        binding: &ExecutionStoreBinding,
        producer: &Principal,
        id: String,
        revision: u64,
        subscription: String,
        event_id: String,
        payload_json: String,
    ) -> Result<Execution, ErrorCode> {
        if producer.tenant != binding.principal.tenant
            || !producer.scopes.contains(&format!("deliver:{subscription}"))
            || subscription == "effects"
            || subscription == "retry"
            || subscription.starts_with("child:")
        {
            return Err(ErrorCode::Denied);
        }
        let record = execution(
            self.store_request(binding, &Request::Get { id: id.clone() })
                .await?,
        )?;
        self.authorize(
            &producer.tenant,
            &producer.actor,
            "deliver",
            &record.route,
            &record.application_digest,
            &id,
            &serde_json::to_vec(&(&revision, &subscription, &event_id, &payload_json))
                .map_err(|_| ErrorCode::Internal)?,
        )?;
        execution(
            self.store_request(
                binding,
                &Request::Deliver {
                    event: fastgentic_contracts::execution::Event {
                        event_id,
                        execution: id,
                        expected_revision: revision,
                        subscription,
                        payload_json,
                        producer: producer.actor.clone(),
                    },
                },
            )
            .await?,
        )
    }
}
