//! Trusted adapter entry point. Identity names are operator bindings, never payload fields.
use super::*;

pub struct EventInvocation<'a> {
    pub tenant: &'a str,
    pub subscription: &'a str,
    pub route: &'a str,
    pub contract: &'a str,
    pub capability: &'a str,
    pub digest: &'a str,
    pub policy: &'a str,
    pub key: &'a str,
    pub input: &'a str,
}

impl ResidentHost {
    /// Resolve a preauthenticated local operator binding for one synchronous operation.
    pub async fn authorize_event(
        &self,
        identity: &str,
        tenant: &str,
        permission: &str,
    ) -> Result<String, String> {
        self.authorize_event_data(identity, tenant, permission, &[])
            .await
    }
    pub async fn authorize_event_data(
        &self,
        identity: &str,
        tenant: &str,
        permission: &str,
        data: &[u8],
    ) -> Result<String, String> {
        let bound = self
            .deployment
            .identities
            .get(identity)
            .filter(|i| i.bearer_sha256.is_none() && i.expires_unix_ms.is_none())
            .ok_or("unknown event principal")?;
        let (actor, expiry) = authenticate(&self.kernel, bound, None).await?;
        if actor.tenant != tenant
            || !actor.scopes.contains(permission)
            || expiry.is_some_and(|at| at <= tokio::time::Instant::now())
        {
            return Err("event permission denied".into());
        }
        self.kernel
            .authorize(
                &actor.tenant,
                &actor.actor,
                "event",
                permission,
                "",
                "",
                data,
            )
            .map_err(|_| "event permission denied")?;
        Ok(actor.actor)
    }

    /// A stable key identifies exactly one execution, including after a lost reply.
    pub async fn consume_event(
        &self,
        identity: &str,
        request: EventInvocation<'_>,
    ) -> Result<Vec<u8>, String> {
        use fastgentic_kernel::contracts::ErrorCode;
        self.refresh_applications().await;
        let bound = self
            .deployment
            .identities
            .get(identity)
            .filter(|i| i.bearer_sha256.is_none() && i.expires_unix_ms.is_none())
            .ok_or("unknown consumer")?;
        let (actor, expiry) = authenticate(&self.kernel, bound, None).await?;
        if actor.tenant != request.tenant
            || !actor
                .scopes
                .contains(&format!("events:consume:{}", request.subscription))
            || !actor.scopes.contains(&format!("invoke:{}", request.route))
            || request.key.len() != 64
            || !request
                .key
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || request.input.len() > 12000
        {
            return Err("consumer denied".into());
        }
        self.kernel
            .authorize(
                &actor.tenant,
                &actor.actor,
                "consume",
                request.subscription,
                request.digest,
                request.key,
                request.input.as_bytes(),
            )
            .map_err(|_| "consumer denied")?;
        let config = self
            .deployment
            .execution_stores
            .get(request.tenant)
            .or(self.deployment.execution_store.as_ref())
            .ok_or("durable store required")?;
        if config.policy_ref != request.policy {
            return Err("policy changed".into());
        }
        let (binding, service_expiry) = self.store_binding(config, request.tenant).await?;
        let run = async {
            self.kernel
                .require_ready_store(&binding)
                .await
                .map_err(|_| "store unavailable")?;
            let id = format!("evt-{}", request.key);
            let record = match self.kernel.execution_status(&binding, &actor, &id).await {
                Ok(r) => r,
                Err(ErrorCode::Unavailable) => self
                    .kernel
                    .start_pinned_execution(
                        &binding,
                        &actor,
                        id.clone(),
                        request.route.into(),
                        request.contract.into(),
                        request.digest,
                        request.capability,
                        request.input.into(),
                        request.policy.into(),
                    )
                    .await
                    .map_err(|_| "pinned admission failed")?,
                Err(_) => return Err("execution denied".into()),
            };
            if record.actor != actor.actor
                || record.route != request.route
                || record.contract != request.contract
                || record.capability != request.capability
                || record.policy_ref != request.policy
                || record.application_digest != request.digest
                || !same_json_input(&record.input_json, request.input)
            {
                return Err("event receipt conflict".into());
            }
            let record = self
                .kernel
                .authorized_saved_receipt(&actor, record)
                .await
                .map_err(|_| "receipt denied")?;
            // A journal worker can return before the independent kernel lease
            // expires. Report the live execution without attempting a new claim.
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| "clock unavailable")?
                .as_millis();
            let state = match record.status {
                Status::Running if u128::from(record.lease_until) > now => record,
                Status::Runnable | Status::Running => self
                    .kernel
                    .drive_step_at_revision(
                        &binding,
                        actor,
                        id,
                        worker_id(),
                        CancellationToken::new(),
                        Some(record.revision),
                    )
                    .await
                    .map_err(|_| "step unavailable")?,
                _ => record,
            };
            execution_receipt(&state)
        };
        let command = self.kernel.observe_gateway("business-event", run);
        if let Some(at) = expiry.into_iter().chain(service_expiry).min() {
            tokio::time::timeout_at(at, command)
                .await
                .map_err(|_| "event grant expired")?
        } else {
            command.await
        }
    }
}
