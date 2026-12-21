//! Unix qualification drivers own their complete process group. On cancellation
//! terminate helpers before the leader can be reaped and its PID reused.
use rig_evals::TargetError;
use rustix::process::{Pid, Signal, kill_process_group};
use std::process::Stdio;
use tokio::{
    io::AsyncReadExt,
    process::{Child, Command},
};
pub struct Driver(Child);
impl Drop for Driver {
    fn drop(&mut self) {
        if let Some(pid) = self.0.id().and_then(|n| Pid::from_raw(n as i32)) {
            let _ = kill_process_group(pid, Signal::KILL);
        }
    }
}
impl Driver {
    pub fn start(cmd: &mut Command) -> Result<Self, TargetError> {
        Ok(Self(
            cmd.stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .process_group(0)
                .kill_on_drop(true)
                .spawn()?,
        ))
    }
    pub fn id(&self) -> Result<u32, TargetError> {
        self.0.id().ok_or("missing child id".into())
    }
    pub async fn finish(mut self) -> Result<Vec<u8>, TargetError> {
        const LIMIT: u64 = 262144;
        let mut bytes = Vec::new();
        self.0
            .stdout
            .take()
            .ok_or("missing pipe")?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .await?;
        if bytes.len() > LIMIT as usize {
            return Err("driver output limit".into());
        }
        if !self.0.wait().await?.success() {
            return Err("driver failed".into());
        }
        Ok(bytes)
    }
}
