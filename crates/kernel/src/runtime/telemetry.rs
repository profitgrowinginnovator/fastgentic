//! Bounded diagnostics, deliberately independent of the transactional audit path.
use super::*;
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};
use std::time::Instant;
use tokio::sync::mpsc;

#[derive(Clone, Debug, serde::Serialize)]
pub struct Observation {
    pub timestamp_ms: u64,
    pub operation: &'static str,
    pub trace: String,
    pub execution: String,
    pub target: String,
    pub digest: Option<String>,
    pub elapsed_us: u64,
    pub outcome: &'static str,
}
#[derive(Default)]
pub(super) struct Diagnostics {
    sink: OnceLock<(mpsc::Sender<Observation>, u32)>,
    dropped: AtomicU64,
    total: AtomicU64,
    failures: AtomicU64,
    elapsed: AtomicU64,
}
#[derive(Debug, serde::Serialize)]
pub struct RuntimeMetrics {
    pub calls: u64,
    pub failures: u64,
    pub elapsed_us: u64,
    pub dropped: u64,
    pub cache_hits: u64,
    pub preparations: u64,
    pub retained_source_bytes: usize,
}
fn tag(tenant: &str, domain: &str, value: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for part in [tenant, domain, value] {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    hex::encode(hash.finalize())
}
// One correlation per request, scoped to the future even if it moves threads.
// Only verified execution-store responses populate it. Never inspect response payloads.
tokio::task_local! {
    static REQUEST: std::cell::OnceCell<(String,String)>;
}
impl Kernel {
    pub(crate) fn correlate(&self, r: &fastgentic_contracts::execution::Execution) {
        let _ = REQUEST.try_with(|cell| {
            cell.get_or_init(|| {
                (
                    tag(&r.tenant, "trace", &r.trace_id),
                    tag(&r.tenant, "execution", &r.id),
                )
            });
        });
    }
    /// Operation is a fixed host-side label. Identifiers stay in the authenticated store.
    pub async fn observe_gateway<T, E>(
        &self,
        operation: &'static str,
        request: impl std::future::Future<Output = Result<T, E>>,
    ) -> Result<T, E> {
        if self.0.diagnostics.sink.get().is_none() && !tracing::enabled!(tracing::Level::INFO) {
            return request.await;
        }
        REQUEST
            .scope(std::cell::OnceCell::new(), async {
                let started = Instant::now();
                let result = request.await;
                let (trace, execution) =
                    REQUEST.with(|cell| cell.get().cloned().unwrap_or_default());
                self.0.diagnostics.publish(|| Observation {
                    timestamp_ms: now(),
                    operation,
                    trace,
                    execution,
                    target: String::new(),
                    digest: None,
                    elapsed_us: started.elapsed().as_micros() as u64,
                    outcome: if result.is_ok() {
                        "receipt"
                    } else {
                        "rejected"
                    },
                });
                result
            })
            .await
    }
    pub fn report_host_failure(&self, operation: &'static str) {
        self.0.diagnostics.publish(|| Observation {
            timestamp_ms: now(),
            operation,
            trace: String::new(),
            execution: String::new(),
            target: String::new(),
            digest: None,
            elapsed_us: 0,
            outcome: "failed",
        });
    }

    /// Install one trusted local diagnostic drain. A full or closed channel
    /// drops only sampled diagnostics. A zero sampling divisor is invalid.
    pub fn subscribe_diagnostics(
        &self,
        capacity: usize,
        every: u32,
    ) -> Option<mpsc::Receiver<Observation>> {
        if !(1..=1024).contains(&capacity) || every == 0 {
            return None;
        }
        let (sender, receiver) = mpsc::channel(capacity);
        self.0.diagnostics.sink.set((sender, every)).ok()?;
        Some(receiver)
    }
    pub async fn runtime_metrics(&self) -> RuntimeMetrics {
        let d = &self.0.diagnostics;
        let p = self.preparation_stats().await;
        RuntimeMetrics {
            calls: d.total.load(Relaxed),
            failures: d.failures.load(Relaxed),
            elapsed_us: d.elapsed.load(Relaxed),
            dropped: d.dropped.load(Relaxed),
            cache_hits: p.hits,
            preparations: p.compilations,
            retained_source_bytes: p.source_bytes,
        }
    }
    pub(super) fn stage(&self, name: &'static str, start: Instant) {
        let elapsed = start.elapsed().as_micros() as u64;

        self.0.diagnostics.publish(|| Observation {
            timestamp_ms: now(),
            operation: name,
            trace: String::new(),
            execution: String::new(),
            target: String::new(),
            digest: None,
            elapsed_us: elapsed,
            outcome: "ok",
        });
    }
    pub(crate) fn record_effect(
        &self,
        tenant: &str,
        trace: &str,
        execution: &str,
        target: &str,
        operation: &'static str,
    ) {
        self.0.diagnostics.publish(|| Observation {
            timestamp_ms: now(),
            operation,
            trace: tag(tenant, "trace", trace),
            execution: tag(tenant, "execution", execution),
            target: tag(tenant, "target", target),
            digest: None,
            elapsed_us: 0,
            outcome: "acknowledged",
        });
    }
    pub(crate) fn record_transition(
        &self,
        r: &fastgentic_contracts::execution::Execution,
        operation: &'static str,
    ) {
        self.0.diagnostics.publish(|| Observation {
            timestamp_ms: now(),
            operation,
            trace: tag(&r.tenant, "trace", &r.trace_id),
            execution: tag(&r.tenant, "execution", &r.id),
            target: tag(&r.tenant, "target", &r.route),
            digest: Some(r.application_digest.clone()),
            elapsed_us: 0,
            outcome: "acknowledged",
        });
    }
}
impl Diagnostics {
    fn publish(&self, build: impl FnOnce() -> Observation) {
        let channel = self.sink.get();
        if channel.is_none() && !tracing::enabled!(tracing::Level::INFO) {
            return;
        }
        let row = build();
        tracing::info!(trace=%row.trace,execution=%row.execution,target=%row.target,pin=?row.digest,operation=row.operation,elapsed_us=row.elapsed_us,outcome=row.outcome);
        let Some((sink, every)) = channel else { return };
        // Deterministic sampling keeps all spans for a trace together.
        if *every > 1
            && u32::from_str_radix(row.trace.get(..8).unwrap_or("0"), 16).unwrap_or_default()
                % every
                != 0
        {
            return;
        }
        if sink.try_send(row).is_err() {
            self.dropped.fetch_add(1, Relaxed);
        }
    }
    pub(super) fn begin(&self, c: &Context, route: &str, depth: u32) -> Option<Observation> {
        if self.sink.get().is_none() && !tracing::enabled!(tracing::Level::INFO) {
            return None;
        }
        Some(Observation {
            timestamp_ms: now(),
            operation: if depth == 0 { "execution" } else { "provider" },
            trace: tag(&c.tenant, "trace", &c.trace),
            execution: tag(&c.tenant, "execution", &c.execution),
            target: tag(&c.tenant, "target", route),
            digest: None,
            elapsed_us: 0,
            outcome: "unknown",
        })
    }
    pub(super) fn finish(&self, item: Option<Observation>, start: Instant, result: &StepResult) {
        let elapsed = start.elapsed().as_micros() as u64;
        self.total.fetch_add(1, Relaxed);
        self.elapsed.fetch_add(elapsed, Relaxed);
        let outcome = match result {
            StepResult::Completed(_) => "completed",
            StepResult::Waiting(_) => "waiting",
            StepResult::Runnable(_) => "runnable",
            StepResult::Failed(f) => {
                self.failures.fetch_add(1, Relaxed);
                match f.code {
                    ErrorCode::Denied => "denied",
                    ErrorCode::Cancelled => "cancelled",
                    ErrorCode::Timeout => "timeout",
                    _ => "failed",
                }
            }
        };
        if let Some(mut row) = item {
            row.elapsed_us = elapsed;
            row.outcome = outcome;

            self.publish(|| row);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn full_and_disconnected_drain_are_lossy_only_for_diagnostics() {
        let kernel = Kernel::new(TrustRoots::new(), Limits::default()).unwrap();
        assert!(kernel.subscribe_diagnostics(0, 1).is_none());
        assert!(kernel.subscribe_diagnostics(1025, 1).is_none());
        assert!(kernel.subscribe_diagnostics(1, 0).is_none());
        let drain = kernel.subscribe_diagnostics(1, 1).unwrap();
        kernel.stage("warmup", Instant::now());
        kernel.stage("warmup", Instant::now());
        drop(drain);
        kernel.stage("warmup", Instant::now());
        assert_eq!(kernel.runtime_metrics().await.dropped, 2);
    }
}
