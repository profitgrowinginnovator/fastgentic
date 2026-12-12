//! Safe native signal handling; the qualification thread owns process cleanup.
use crate::Result;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(crate) struct Cancellation {
    requested: Arc<AtomicBool>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Cancellation {
    #[cfg(test)]
    pub(crate) fn fixture() -> Self {
        Self::for_cleanup()
    }
    /// Bounded teardown must finish after the owning operation is cancelled.
    #[cfg(any(test, all(target_os = "macos", target_arch = "aarch64")))]
    pub(crate) fn for_cleanup() -> Self {
        Self {
            requested: Arc::new(AtomicBool::new(false)),
            stop: None,
            thread: None,
        }
    }
    pub(crate) fn install() -> Result<Self> {
        let requested = Arc::new(AtomicBool::new(false));
        let shared = Arc::clone(&requested);
        let (stop, mut stopped) = tokio::sync::oneshot::channel();
        let (ready, started) = std::sync::mpsc::sync_channel(1);
        let thread = std::thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(_) => {
                    let _ = ready.send(false);
                    return;
                }
            };
            runtime.block_on(async move {
                #[cfg(unix)]
                {
                    use tokio::signal::unix::{SignalKind, signal};
                    let (Ok(mut interrupt), Ok(mut terminate)) = (
                        signal(SignalKind::interrupt()),
                        signal(SignalKind::terminate()),
                    ) else {
                        let _ = ready.send(false);
                        return;
                    };
                    let _ = ready.send(true);
                    tokio::select! {
                        _ = interrupt.recv() => shared.store(true, Ordering::SeqCst),
                        _ = terminate.recv() => shared.store(true, Ordering::SeqCst),
                        _ = &mut stopped => {}
                    }
                }
                #[cfg(windows)]
                {
                    let Ok(mut interrupt) = tokio::signal::windows::ctrl_c() else {
                        let _ = ready.send(false);
                        return;
                    };
                    let _ = ready.send(true);
                    tokio::select! {
                        _ = interrupt.recv() => shared.store(true, Ordering::SeqCst),
                        _ = &mut stopped => {}
                    }
                }
            });
        });
        if started.recv_timeout(std::time::Duration::from_secs(5)) != Ok(true) {
            let _ = stop.send(());
            return Err("could not install native qualification cancellation handlers".into());
        }
        Ok(Self {
            requested,
            stop: Some(stop),
            thread: Some(thread),
        })
    }
    pub(crate) fn check(&self, stage: &str) -> Result<()> {
        if self.requested.load(Ordering::SeqCst) {
            Err(super::StageError::Cancelled(stage.to_owned()).into())
        } else {
            Ok(())
        }
    }
}
impl Drop for Cancellation {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
