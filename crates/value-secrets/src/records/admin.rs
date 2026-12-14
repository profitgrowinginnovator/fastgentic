//! Freshly authorized administration with explicit uncertain-write outcomes.
use super::*;

pub enum Change {
    Add {
        envelope: Envelope,
    },
    Update {
        expected_revision: u64,
        expected_value_version: u64,
        envelope: Envelope,
    },
    Remove {
        expected_revision: u64,
        expected_value_version: u64,
        metadata: Metadata,
    },
}
#[derive(Debug, Eq, PartialEq)]
pub enum Outcome {
    Applied { record: RecordMetadata },
    Conflict,
    Rejected { code: Error },
    UnknownEffect { code: Error },
}
impl StoreBinding {
    /// Authenticate before preparing encryption/input, then check lease expiry
    /// before SQL and before returning. A write that may have run is never
    /// classified as a known rejection or automatically retried.
    pub async fn mutate_with_identity<P, Prepared, F, Sql, A, Auth>(
        &self,
        authority: (&AdminGrant, &str),
        target: (&str, AdminOperation),
        prepare: P,
        sql: F,
        authenticate: A,
    ) -> Outcome
    where
        P: FnOnce() -> Prepared,
        Prepared: Future<Output = Result<Change, Error>>,
        F: FnOnce(Value) -> Sql,
        Sql: Future<Output = Result<Value, Error>>,
        A: FnOnce(Value) -> Auth,
        Auth: Future<Output = Result<Value, Error>>,
    {
        let (grant, actor) = authority;
        let (name, operation) = target;
        let prepared = async {
            if operation == AdminOperation::List {
                return Err(Error::InvalidInput);
            }
            grant
                .authorize(actor, &self.scope, name, operation)
                .map_err(|_| Error::Denied)?;
            let expected = crate::identity::admin_permission(&self.scope, name, operation)?;
            let projection = authenticate(json!({"op":"authorize","scopes":[expected]})).await?;
            let lease = crate::identity::Lease::checked_permission(
                actor,
                &self.scope,
                &expected,
                projection,
            )?;
            lease.check()?;
            let change = prepare().await?;
            let (request, expected) = match (operation, change) {
                (AdminOperation::Add, Change::Add { envelope }) => {
                    if envelope.metadata.name != name {
                        return Err(Error::Denied);
                    }
                    let request = self.add(grant, actor, &envelope)?;
                    (
                        request,
                        RecordMetadata {
                            name: name.into(),
                            record_revision: 1,
                            value_version: 1,
                            state: State::Present,
                        },
                    )
                }
                (
                    AdminOperation::Update,
                    Change::Update {
                        expected_revision,
                        expected_value_version,
                        envelope,
                    },
                ) => {
                    if envelope.metadata.name != name || envelope.metadata.state != State::Present {
                        return Err(Error::Denied);
                    }
                    let request = self.change(
                        grant,
                        actor,
                        expected_revision,
                        expected_value_version,
                        &envelope.metadata,
                        Some(&envelope),
                    )?;
                    (
                        request,
                        RecordMetadata {
                            name: name.into(),
                            record_revision: expected_revision
                                .checked_add(1)
                                .ok_or(Error::Exhausted)?,
                            value_version: envelope.metadata.version,
                            state: State::Present,
                        },
                    )
                }
                (
                    AdminOperation::Remove,
                    Change::Remove {
                        expected_revision,
                        expected_value_version,
                        metadata,
                    },
                ) => {
                    if metadata.name != name || metadata.state != State::Removed {
                        return Err(Error::Denied);
                    }
                    let request = self.change(
                        grant,
                        actor,
                        expected_revision,
                        expected_value_version,
                        &metadata,
                        None,
                    )?;
                    (
                        request,
                        RecordMetadata {
                            name: name.into(),
                            record_revision: expected_revision
                                .checked_add(1)
                                .ok_or(Error::Exhausted)?,
                            value_version: metadata.version,
                            state: State::Removed,
                        },
                    )
                }
                _ => return Err(Error::InvalidInput),
            };
            lease.check()?;
            Ok((request, expected, lease))
        }
        .await;
        let (request, expected, lease) = match prepared {
            Ok(prepared) => prepared,
            Err(code) => return Outcome::Rejected { code },
        };
        let reply = match sql(request).await {
            Ok(reply) => reply,
            Err(code) => return Outcome::UnknownEffect { code },
        };
        if let Err(code) = lease.check() {
            return Outcome::UnknownEffect { code };
        }
        match revision_row(&reply) {
            Ok(None) => Outcome::Conflict,
            Ok(Some((revision, version, state)))
                if revision == expected.record_revision
                    && version == expected.value_version
                    && state == expected.state =>
            {
                Outcome::Applied { record: expected }
            }
            _ => Outcome::UnknownEffect {
                code: Error::Integrity,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (StoreBinding, AdminGrant, Metadata) {
        let scope = Scope {
            project: "p".into(),
            environment: "e".into(),
            application: "a".into(),
            tenant: "t".into(),
        };
        let grant = AdminGrant {
            actor: "operator".into(),
            scope: scope.clone(),
            names: ["model-key".into()].into(),
            operations: [AdminOperation::Remove].into(),
        };
        let metadata = Metadata {
            schema_version: 1,
            scope: scope.clone(),
            name: "model-key".into(),
            version: 2,
            state: State::Removed,
        };
        (StoreBinding::new(scope).unwrap(), grant, metadata)
    }
    fn projection(grant: &AdminGrant, permission: String) -> Value {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        json!({"contract_version":1,"actor":grant.actor,"tenant":grant.scope.tenant,"scopes":[permission],"expires_unix_ms":now+60000})
    }
    #[tokio::test]
    async fn runtime_authority_cannot_prepare_or_dispatch_an_admin_mutation() {
        let (binding, grant, _) = fixture();
        let reply = projection(
            &grant,
            crate::identity::permission(&grant.scope, "model-key").unwrap(),
        );
        let outcome = binding
            .mutate_with_identity(
                (&grant, "operator"),
                ("model-key", AdminOperation::Remove),
                || async { panic!("unauthorized caller prepared encryption") },
                |_| async { panic!("unauthorized caller reached SQL") },
                |_| async { Ok(reply) },
            )
            .await;
        assert_eq!(
            outcome,
            Outcome::Rejected {
                code: Error::Denied
            }
        );
    }
    #[tokio::test]
    async fn attempted_write_failure_is_uncertain_and_never_retried() {
        let (binding, grant, metadata) = fixture();
        let reply = projection(
            &grant,
            crate::identity::admin_permission(&grant.scope, "model-key", AdminOperation::Remove)
                .unwrap(),
        );
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let outcome = binding
            .mutate_with_identity(
                (&grant, "operator"),
                ("model-key", AdminOperation::Remove),
                || async {
                    Ok(Change::Remove {
                        expected_revision: 1,
                        expected_value_version: 1,
                        metadata,
                    })
                },
                |_| async {
                    calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Err(Error::Unavailable)
                },
                |_| async { Ok(reply) },
            )
            .await;
        assert_eq!(
            outcome,
            Outcome::UnknownEffect {
                code: Error::Unavailable
            }
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
    #[tokio::test]
    async fn cas_conflict_and_valid_receipt_have_distinct_outcomes() {
        let (binding, grant, metadata) = fixture();
        for (rows, expected) in [
            (json!([]), Outcome::Conflict),
            (
                json!([[2, 2, "removed"]]),
                Outcome::Applied {
                    record: RecordMetadata {
                        name: "model-key".into(),
                        record_revision: 2,
                        value_version: 2,
                        state: State::Removed,
                    },
                },
            ),
            (
                json!([[3, 2, "removed"]]),
                Outcome::UnknownEffect {
                    code: Error::Integrity,
                },
            ),
        ] {
            let reply = projection(
                &grant,
                crate::identity::admin_permission(
                    &grant.scope,
                    "model-key",
                    AdminOperation::Remove,
                )
                .unwrap(),
            );
            let metadata = metadata.clone();
            let actual = binding
                .mutate_with_identity(
                    (&grant, "operator"),
                    ("model-key", AdminOperation::Remove),
                    || async {
                        Ok(Change::Remove {
                            expected_revision: 1,
                            expected_value_version: 1,
                            metadata,
                        })
                    },
                    |_| async { Ok(json!({"results":[{"rows":rows}]})) },
                    |_| async { Ok(reply) },
                )
                .await;
            assert_eq!(actual, expected);
        }
    }
}
