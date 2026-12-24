# Sharing invoice and onboarding work

Use the [team workspace](team-workspace.json) to review the same two tasks in multiple tabs. The [practice workspace](README.md) has eight richer personal cases. Its row actions and the shared claim queue are separate configurations.

[![Two pending tasks in the shared inbox](team/team-desktop.png)](team/team-desktop.png)

[Phone in dark mode](team/team-mobile.png) · [Review a claimed invoice](team/team-detail.png) · [Browser results](team/check.log) · [Restart results](team/resume.log)

## Try it

For the packaged two-person demo, [open the review desk](../../demos/webchat.md#invoice-and-onboarding-desk). The steps below describe the separate team qualification fixture.

1. Open Northbank Print in one tab with **Open & claim**. Switch to another tab. The inbox refreshes on return. If two people submit the same offer, only the winner can decide. The other can reload to see the current assignment.
2. Compare the invoice with order 7184 and choose **Approve**. In a second tab open Noor Hamid, expand **Reject**, supply the reason and submit.
3. Return to a third tab. The open queue should be empty. Open **Work history** to inspect the decisions. A refresh never submits an action. A full page reload requires the invite code again.

The test participants are five eligible reviewers. Every reviewer can access both queues. This tests concurrent ownership, independent sign-in and recovery. Buyer, seller, agent and firm permissions still require their own signed property workflow and privacy checks.

## How the shared launcher works

Local webchat reads `principals.json` and matches each digest to a private `invitations/<participant>` file. A single matching `invitation` also works. On Unix, use mode 0700 for the profile and invitations directory and 0600 for each file. A prepared workspace uses its verified service credentials instead. Supply distinct principals and actors, at most 32. Incomplete or ambiguous sets disable automatic sign-in for the group. The gateway operator is excluded.

Only run this on a private workstation with trusted local assets. The browser opener receives a private temporary file path. Each file redirects to loopback with a random single-use fragment valid for 60 seconds. The local client removes the fragment, then exchanges the ticket for a short access token and a rotating, in-memory renewal valid up to four hours. Each tab owns its session. Use `--no-open` to see only the URL and fallback codes in an interactive terminal. Keep those reusable codes private. SSO and previously published runtime pins retain their sign-in paths.

## Reproduce the signed browser test

Use a fresh private directory. Prepare the [durable baseline](durable.md) through the web build, with the qualified installed registry, compiler tools and WASI P3 guests. For this exercise build the SQLite guest with both `execution-history,audited-workforce` and retain the pinned bytes under `target/pc15-guests`. The test checks its SHA-256 before use. Install SDK dependencies and supply Chromium and axe-core as in [qualification](qualification.md). The recorded run used an equivalent baseline at `target/resumable`.

```sh
set -eu
umask 077
export WORK_BUILD=target/pc15-guests
export P3_DEV_ROOT="$PWD/target/history-install/libexec/fastgentic/tools"
export REGISTRY="$PWD/target/history-install/libexec/fastgentic/registry"
export BROWSER_QUEUE_FIXTURE="$PWD/target/team-demo"
cargo test --release --offline --locked -p fastgentic-compiler --test flow_rules -- --ignored --exact work::browser_queue_fixture --nocapture
cargo test --release --locked -p fastgentic --test signed_inbox -- --ignored --exact prepare_shared_inbox --nocapture
npm run build --prefix sdk
node sdk/embed/build-workspace.mjs docs/prototypes/pc15/team-workspace.json target/web-team
node sdk/tests/team-fixture.mjs "$BROWSER_QUEUE_FIXTURE" target/durable target/web-team 49541
```

Use the command under **Try it** for manual review. For automated verification use a fresh fixture instead, starting the existing managed service in a private terminal.

```sh
target/release/fastgentic demo-service "$BROWSER_QUEUE_FIXTURE/launch.json"
```

Within one minute, run the browser test in a second terminal with the same environment. Leave the service running for at least 40 seconds after the browser finishes so the worker can settle, then stop it. Then run the recovery test.

```sh
node sdk/tests/team-queue.mjs "$BROWSER_QUEUE_FIXTURE" target/a11y/node_modules/axe-core/axe.min.js
# After stopping the service
cargo test --release --offline --locked -p fastgentic --test signed_inbox -- --ignored --exact verify_shared_inbox --nocapture
```

The application test restores the two signed inputs into a fresh shared store and abandons a 30-second execution lease to test recovery. Use only the synthetic inputs from this fixture. Never replay live effects this way.

The Rust fixture provisions synthetic worker eligibility and evidence and starts the signed invoice and onboarding flows. The browser fixture creates a temporary test trust root and identities. Webchat requires a signed single-layout entry and uses the existing gateway, workforce review route, versioned presentation and server-issued action references. The team configuration sets `inboxOnly` to avoid exposing a second set of case decisions. The provider records the decisions durably. The source fixture now gives both workflows one execution store. The shared test store is dedicated to this profile. Its operator authorizes waking every due timer in the store. The resident host wakes due timers and resumes eligible work under the original actor. The recovery test reads the saved outcomes and checks both signed application digests. Earlier runs used a separate manual wake. See the [current qualification record](../../evidence/PR-PC-15.md) for scope and acceptance.

The browser test reads the private ticket handoff directly and runs in one Chromium context. The separate interactive launcher test counted five distinct labelled codes with `--no-open`. A subsequent interactive run on macOS used the default browser opener with the command above. A previously empty execution store recorded [one completed signed entry for each of five actors](team/mac-launch.txt) without manual code entry. Window grouping depends on browser settings. Other operating systems remain unverified. An initial test waited for a hidden Reject button and was corrected to expand the disclosure first.
