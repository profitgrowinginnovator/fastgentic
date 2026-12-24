# PC-15 entry checks

The [run record](../PR-PC-15.md) gives prerequisites, commands, failures and
digests. A clean build covers packaging only. The last column identifies
which behavior was exercised or still needs verification.

| Entry | Route or test | Evidence and boundary |
| --- | --- | --- |
| Hello | [Default CLI project](../../../examples/README.md#hello-from-a-clean-install) | The CLI generates the definition. Echo, export and a failed watch update preserved the active application. |
| Toy | [Extension registry](../../../examples/README.md#use-your-qualified-extension-registry) | The signed text extension returned Hello Ada. The alternate extension and drift checks are compiler fixtures. |
| Invoice | [CLI and SDK](../../../examples/invoice/README.md) | The v1 gateway validated both flags. Version 2 requires a separate reviewer. The paired restore, rejection, conflict and approved amount are in [signed intake](../../../tests/signed_intake.rs). The installed reviewer exercise used a private offline deployment. |
| Onboarding | [Starter](../../../examples/onboarding/application.json) and [review flow](../../../examples/onboarding/review.json) | Consent reached identity checking. The separate signed queue exercised assignment, independent rejection and continuation. |
| Practice desk | [Two independent sessions](../../../examples/review-desk/README.md) | Browser checks cover sign-in, denial, decisions and saved progress. Both designs received owner approval. |
| Shared inbox | [Five participants](../../../examples/shared-inbox/README.md) | Source qualification uses synthetic accounts, two signed parents and one shared queue. Claim conflict, history, restart and headless read passed. No published package is claimed. |
| Parallel | [Warehouse](../../../examples/parallel/application.json) and [signed test](../../../tests/signed_parallel.rs) | Reverse completion, missing input, cancellation and compiler limits passed. The nested advisory material is a separate test input. |
| Model fixtures | [Rig evaluation](../../../examples/demo-models/README.md) | Four local decision cases and the signed advised intake ran with Qwen2.5 7B. No hosted Jev operation or calibrated local confidence is claimed. |
| Infrastructure | [Local profile](../../../examples/infrastructure/README.md) | The signed artifact put and read exercise a generic provider. Enterprise and external profiles need their own operator credentials. |
| Federation | [Protocol client](../../../examples/federation/protocol-parity-check.mjs) | Two independent receivers, wrong tenant, version denial and fallback. Domain-specific buyer and seller journeys remain with PC-17. |
| Scenario manifests | [Runner](../../../examples/scenarios/check.mjs) | The [shipped scenario receipts](../pr-20/scenario-integration.log) show two authenticated executions per manifest and zero replay invocations. Five additional SDK tests passed with `node --test sdk/tests/scenario.test.mjs`. This is a synthetic inspection fixture. |
| Headless | [Shared work client](../../../examples/embedded-headless/README.md) | The browser and independent client read the same signed workforce presentation. |
| React | [Device definition](../../../examples/embedded-react/device.json) and [release manifest](../../../examples/embedded-react/release/bundle.json) | [Installed React](../PR-PC-15.md#installed-react-and-scenario-evidence) completed both onboarding actions. The [historical signed browser](../pr-14/final-workspaces-rerun.log) also exercised the topology workspace. The network reader stays under PC-16. |
| React Native | [Starter](../../../examples/embedded-react-native/StarterApp.jsx) and [mobile workflow](../../../.github/workflows/hosted-mobile.yml) | Android passed on the published revision. Five iOS tests passed on `f6a0f443`. The [picker rerun](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51576716294/job/159414692646) passed on `d726513b` after the harness change. |

The [caller inventory](callers.tsv) and [SQL dispositions](migration.json)
track the retained paths. The kernel, compiler and PostgreSQL qualification
fixtures still require the six historical SQL inputs. PC-15 owns these
compatibility fixtures until replacement engine qualification and old
release recovery no longer use them. New starters and SDK bundles use
typed JSON. Existing site recipes keep their signed statements.
