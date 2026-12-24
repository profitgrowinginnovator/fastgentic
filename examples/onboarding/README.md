# Customer onboarding

Use [Review Desk](../review-desk/README.md) to practise a consent decision privately. Use [Shared Inbox](../shared-inbox/README.md) to claim the Noor Hamid case and review the discrepancy with a team. Each demo requires a separate signed publication. Follow the [version 2 preparation guide](../../docs/operations/self-describing-demos.md) for local mirrors, templates and offline recovery.

## Run the consent starter

With the matching development CLI and templates, create a new project in a private directory.

```sh
fastgentic init demo-onboarding --example onboarding
cd demo-onboarding
fastgentic build application.json -o application.wasm
fastgentic run application.wasm --profile local
```

In a second terminal in that project, run `fastgentic invoke onboarding.start --input input.json`. The [sample input](input.json) contains a synthetic reference and explicit consent. The [starter](application.json) returns `awaiting_identity_check` when consent is true and `awaiting_consent` when it is false. Neither outcome grants approval.

The [independent review flow](review.json) is included by the [team package](../shared-inbox/webchat.json). An application input describes one case. Deployment settings belong in the separate document generated from the verified WASM. Keep real customer data, credentials and invitations out of both example source files and release assets.
