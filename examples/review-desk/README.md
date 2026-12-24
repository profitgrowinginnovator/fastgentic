# Review desk

Practice invoice review and customer onboarding at your own pace. Alex and Mina each have eight cases with separate progress. A decision in one tab leaves the other participant’s cases unchanged.

[![Invoice and onboarding practice cases](../../docs/prototypes/pc15/screens/desk-1440-light.png)](../../docs/prototypes/pc15/screens/desk-1440-light.png)

## Try the practice cases

Follow the [installation and launch instructions](../../README.md#invoice-and-onboarding). The published demo requires a signed snapshot and Fastgentic 0.5.2 or later.

1. Compare the **Northbank Print** order and delivery record. Choose **Release to payment queue** to review scheduling. The example moves no money.
2. Open **Noor Hamid** and choose **Record consent**. Follow the identity and address checks.
3. Stop the server and use the printed `fastgentic demo run review-desk --resume <session-id>` command. Sign in as the same person to see the saved decisions.

[Webchat configuration](webchat.json) · [Saved decisions](../../docs/prototypes/pc15/history/history-restored-1440-dark.png) · [Mobile onboarding](../../docs/prototypes/pc15/screens/consent-detail-390-dark.png)

For reviewers who need to claim the same tasks, use the separate [Shared inbox](../shared-inbox/README.md).

## Version 2 candidate

The [descriptor](demo.json) selects a separate signed application. This example has no operator settings or model credentials. See [prepare and verify](../../docs/operations/self-describing-demos.md) for offline use and recovery. After publication, run the following commands.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@published:examples/review-desk/demo.json
fastgentic demo run review-desk
```
