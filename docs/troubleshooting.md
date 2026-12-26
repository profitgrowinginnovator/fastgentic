# Troubleshooting

| Symptom | Check |
| --- | --- |
| JSON parsing or lowering fails | Open the named source file. Validate field types, graph references, nonempty steps and the capability kind's permission ceiling. The frozen compiler can report a lowering failure without a nested JSON pointer. |
| Unknown dependency or digest mismatch | Install the reviewed registry and verify the pinned component bytes. |
| Unknown signer, signature failure or expired manifest | Check the operator trust store and the component's matching release file. Rebuild and sign a new release when required. |
| Resource admission failure | Inspect the component and the operator budgets. Check store, memory and table requirements before changing limits. |
| Missing provider or denied route | Check the signed route, fixed caller identity and permitted file or network scope. |
| Local service unavailable | Start run in the project directory, check socket ownership and inspect diagnostics on stderr. |
| P3 source build fails | Use the qualified Rust guest nightly, SDK 34 P3 sysroot and matching WAC and wasm-tools. Release users can run the bundled guests without installing the guest toolchain. |
| Cloud authentication or readiness fails | Inspect the explicit project, region, IAM invoker settings, runtime identity, external database, scheduler and mounted secret versions. |
| Inference result differs | Verify the model digest, provider connection, retrieval ACLs, prompt budget and evaluation set. Preserve the model receipt. |

## Restoring a signed demo

If a cached assisted demo reports a missing file after switching from hosted inference, check that the operator has already prepared the pinned local model collection. Follow [cache and recovery](operations/self-describing-demos.md#cache-and-recovery) before starting a new session. Keep the existing installation and its settings generation for any pending case.
