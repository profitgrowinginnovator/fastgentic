# Shared inbox

Five reviewers share two tasks. Claiming one reserves it for you. Another reviewer can work on the other task.

[![The two review tasks in Fastgentic webchat](../../docs/prototypes/pc15/team/team-desktop.png)](../../docs/prototypes/pc15/team/team-desktop.png)

1. Open **Northbank Print** with **Open & claim**. Switch to another reviewer tab and check the assignment. Return to the first tab to compare order 7184 and the delivery evidence.
2. Choose **Approve**. In another tab open **Noor Hamid**, check the address discrepancy and choose **Reject** with an explanation.
3. Return to the inbox and open **Work history**. Those two outcomes also match the restart test.

[Phone layout](../../docs/prototypes/pc15/team/team-mobile.png) · [Claimed invoice](../../docs/prototypes/pc15/team/team-detail.png) · [Individual practice cases](../review-desk/README.md)

## Run from source

From the checkout root, prepare the [durable baseline](../../docs/prototypes/pc15/durable.md#reproduce-the-local-exercise) at `target/durable`, the [audited P3 guests](../../docs/evidence/PR-PC-15.md#reproduce-the-provider-tests) and the installed registry. Keep the practice server separate. The commands below create a fresh private profile for the team. Run them in a private interactive terminal on the qualified Apple Silicon development machine.

```sh
set -eu
umask 077
export WORK_BUILD=target/pc15-guests
export P3_DEV_ROOT="$PWD/target/history-install/libexec/fastgentic/tools"
export REGISTRY="$PWD/target/history-install/libexec/fastgentic/registry"
export BROWSER_QUEUE_FIXTURE="$PWD/target/shared-inbox"
test ! -e "$BROWSER_QUEUE_FIXTURE"
cargo build --release --locked -p fastgentic --bin fastgentic
cargo test --release --locked -p fastgentic-compiler --test flow_rules -- --ignored --exact work::browser_queue_fixture
cargo test --release --locked -p fastgentic --test signed_inbox -- --ignored --exact prepare_shared_inbox --nocapture
npm run build --prefix sdk
node sdk/embed/build-workspace.mjs examples/shared-inbox/workspace.json target/web-inbox
node sdk/tests/team-fixture.mjs "$BROWSER_QUEUE_FIXTURE" target/durable target/web-inbox 49541
target/release/fastgentic demo run "$BROWSER_QUEUE_FIXTURE/workspace/profile" --local-webchat "$BROWSER_QUEUE_FIXTURE/workspace/web"
```

The CLI opens five tabs. Leave the server running for at least 40 seconds after both decisions so the 30-second test lease can expire and the signed workflows can finish. Run only one server against the profile at a time. To return to the same session, repeat only the last command with the same directory. After stopping the server, follow the [restart check](../../docs/prototypes/pc15/team.md#reproduce-the-signed-browser-test) if you chose the outcomes above.

The [workspace](workspace.json) selects the invoice and onboarding queues. The [invoice policy](../invoice/review.json) and [onboarding policy](../onboarding/review.json) run as signed WASI P3 applications. The shared workforce provider checks eligibility, ownership and revisions. Webchat uses the signed entry and the JSON-render catalogue. Changing a queue name in the workspace grants no access.

This is a local qualification example with synthetic people and records. The browser test provisions temporary trust and credentials. The resident workspace resumes the signed flows automatically. A separate recovery test checks the saved results after shutdown. There is no published shared-inbox package yet.

## Version 2 candidate

The [descriptor](demo.json) selects a separate signed application. This example has no operator settings or model credentials. See [prepare and verify](../../docs/operations/self-describing-demos.md) for offline use and recovery. After publication, run the following commands.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/shared-inbox/demo.json
fastgentic demo run shared-inbox
```
