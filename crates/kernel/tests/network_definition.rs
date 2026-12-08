//! Compare the signed network components' exports to the compiler's canonical bytes.
#[allow(dead_code)]
mod profile_support;

use profile_support::{actor, kernel, register_contract, root};
use std::fs;

#[tokio::test]
#[ignore = "compose the PR-12 fixtures with scripts/pr12/build.py first"]
async fn signed_network_definitions_round_trip() {
    let kernel = kernel();
    for (package, route, contract) in [
        ("application", "incident", "network.incident@1"),
        ("dispatch", "lookup", "dispatch.lookup@1"),
    ] {
        let directory = root().join("target/pr-12").join(package);
        let wasm = fs::read(directory.join("application.wasm")).unwrap();
        register_contract(&kernel, route, contract.into(), &wasm, &[], None).await;
        let exported = kernel
            .export_definition(actor(route, &[]), route.into())
            .await
            .unwrap();
        assert_eq!(
            exported,
            fs::read(directory.join("definition.json")).unwrap()
        );
    }
}
