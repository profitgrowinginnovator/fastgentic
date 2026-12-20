# Tutorial: pause for human work

To configure a shared inbox, [set a quorum, deadline and escalation role](../application-blueprint.md#put-the-decision-in-the-right-inbox). The walkthrough below covers the separate document review in House Buying.

Follow a synthetic House Buying case into contract review. The [signed application](../../examples/house-buying/application.json) offers work to eligible reviewers and waits durably for an authenticated deliverable. An independent peer reviews it before the case can continue.

## Open the review workspace

Follow the [House Buying source prerequisites](../demos/source-development.md) on Apple Silicon macOS. That path uses a local model and starts real signed workspaces with synthetic records, roles and contracts. Use a disposable session from the configured repository root:

```sh
node examples/house-buying/start.mjs target/human-task-tutorial
```

Use the printed URLs and credential locations. Progress the case using the [House Buying walkthrough](../../examples/house-buying/README.md), then follow the [legal workspace guide](../../examples/house-buying/portal/README.md) to open and claim the review as the assigned reviewer. Leave the claimed task waiting for the reviewer’s findings and document revision. Keep credentials and documents in the private session directory.

## Resume the waiting case

Stop the service with Ctrl-C after claiming the review and before submitting it for peer review. From the same configured source checkout, reopen the existing session.

```sh
node examples/house-buying/start.mjs target/human-task-tutorial --resume
```

To check workspace isolation, try a credential issued for a different workspace and confirm access is denied. Sign in with the original reviewer credential and reopen the assigned task. Check that the claim and pinned document are still available.

Follow the legal workspace guide to retrieve the original DOCX, attach the verified redlined revision and choose **Submit for peer review**. In a separate browser profile, sign in with the issued peer credential, inspect the submitted revision and choose **Countersign contract**. The [recorded signed qualification](../evidence/PR-20.md) covers restart and genuine tracked changes.

Use a fresh session directory for a clean exercise. Keep the previous one private if you want to review its audit history.
