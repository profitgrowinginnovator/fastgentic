# Headless SDK examples

[Run an agent](run.mjs) connects to the local streaming example in the
[SDK quickstart](../../docs/sdk/release-quickstart.md).

For a [prepared team package](../shared-inbox/README.md), keep preparation and credential import on the operator host. A headless client only needs the authenticated gateway and a participant identity. The source check below uses a private fixture profile. Prepared gateway compatibility is tracked in the [client migration matrix](../../docs/evidence/PR-PC-15.5.md#example-migration-matrix).

[Read work](work.mjs) requests the same signed screen as Fastgentic
webchat. Supply the gateway URL, a callback returning a short-lived access
token and the queue names from your workspace JSON. The server checks
eligibility and returns the actions available to this participant. This
read-only example returns labels and omits task contents and references.

For an isolated integration check, build the SDK and run
`node sdk/tests/build-examples.mjs`. Start a fresh
[shared inbox](../shared-inbox/README.md#run-from-source). Use the private
profile path from that guide. For the installed shared inbox, set
`BROWSER_QUEUE_FIXTURE` to the private session directory with
`website-launch.json`. The check exchanges the test invitation on loopback
and requests the server-authorized queue list. Run the first command before claiming any
work and the second after recording both decisions.

```sh
node sdk/tests/team-headless.mjs "$BROWSER_QUEUE_FIXTURE" before
node sdk/tests/team-headless.mjs "$BROWSER_QUEUE_FIXTURE" after
```

The test exchanges one synthetic invitation on loopback. The sample
itself never reads invitations or implements authentication.
