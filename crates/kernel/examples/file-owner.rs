//! Test process for bootstrap ownership and SIGKILL recovery. No production key.
use ed25519_dalek::SigningKey;
use fastgentic_kernel::{
    FileGrant, Kernel, Limits,
    artifact::{TrustRoot, TrustRoots},
};
use std::io::Write;
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<_> = std::env::args().collect();
    let key = SigningKey::from_bytes(&[25; 32]);
    let roots: TrustRoots = [(
        "test-owner".into(),
        TrustRoot {
            key: key.verifying_key(),
            valid_until_unix_ms: 4_102_444_800_000,
            revoked: false,
        },
    )]
    .into();
    let kernel = Kernel::new(roots, Limits::default()).unwrap();
    kernel
        .register_scoped(
            "state".into(),
            std::fs::read(&args[1]).unwrap(),
            std::fs::read(&args[2]).unwrap(),
            vec![FileGrant {
                scope: "fs:state".into(),
                path: args[3].clone().into(),
                guest_path: "/data".into(),
                read_only: false,
            }],
        )
        .await
        .unwrap();
    println!("OWNER_READY");
    std::io::stdout().flush().unwrap();
    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    drop(kernel);
}
