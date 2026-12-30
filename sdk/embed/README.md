# Fastgentic webchat

In React, import `FastgenticWebchat` from `@fastgentic/react` and load
`@fastgentic/react/presentation.css` and `@fastgentic/react/webchat.css`.

For a plain page, use the standalone assets:

```sh
npm run build
node embed/build.mjs ../target/webchat-embed/webchat.js
```

Load the generated stylesheet and script. From the host's JavaScript, call
`Fastgentic.mountWebchat(container, options)`. The return value has `update`
and `unmount` methods. Keep the same mounted element for layout or theme changes.

The host supplies the authorized thread, release digest, registered turn alias,
input encoder, and a callback that resolves the current access token. Use an
opaque session key and change it whenever the active principal or effective
permissions change. The component aborts network activity and clears visible
conversation state when that key changes or the widget unmounts. Serve the
gateway at the same origin or use an authorized host integration.

The optional attachment callback handles storage through the host's
authorized upload service and must return a reference and display name. The
input encoder maps that reference to the declared signed capability contract.
The widget exposes an attachment control when the host supplies this callback.

Hosts with a signed upload capability that accepts `data_hex` and returns
`{ digest, bytes }` can use `FastgenticClient.putAttachment` as the
attachment callback. It accepts small files up to 2,048 bytes, verifies the
digest and byte count in the receipt, and gives the composer the file name
and digest reference. The signed capability can call the existing `local.artifacts@1` provider.
Configure it to enforce storage access,
media-type validation and the required content scanning policy.

The webchat negotiates the authenticated journal stream when the
gateway supports it. The stream carries durable execution updates,
signed view changes and committed replies. Short responses reconnect
from the last accepted cursor using the host's access-token callback.

## Shared work inbox

Set the optional workspace configuration field `"workQueues": ["sale", "discount"]`
to render a reviewer inbox in webchat. Omit it to keep the existing layout.
Use one through eight distinct queue identifiers. Each requires an explicit
review grant. The configuration selects the queues to request and confers
no access. Supply the same list as the React webchat workQueues prop when
embedding directly.

The client posts work screen requests to the existing workforce/review route.
The provider supplies the page, catalogue spec and action references. The
browser submits a reference and any requested form input, then replaces the
screen with the response. Reload after a disconnect reads current state.
It never resubmits a decision automatically. See the
[operator prerequisites](../../HUMAN_WORK.md#authoring-a-shared-queue).

## Shared workspace sign-in

Build the shared workspace with the usual bindings. The default development
profile asks for an **Invite code** on loopback. Paste the code printed by
`fastgentic demo run` in a private terminal, then select **Open workspace**.
The workspace exchanges the code for a session in memory. No file picker
or email service is involved. With several identities, obtain only the
participant code assigned to you. A digest alone cannot recover a code.

For a prepared demo, follow the [webchat walkthrough](../../docs/demos/webchat.md). Keep private invitations and principal digests outside the public web directory.

For organisational sign-in, use a public client file outside the application
definition. For example, use the following shape with operator-provided values.

```json
{"issuer":"https://identity.example","clientId":"workspace","scopes":["profile"]}
```

```sh
node embed/build-workspace.mjs workspace.json output --oidc public-client.json
```

Serve the output at the HTTPS root on the gateway origin. Register that
exact origin with a trailing slash for the browser redirect. Exclude the
callback query from access logs. Permit the authorisation popup and allow
the workspace origin at the trusted issuer. Use the public code client,
gateway audience, immutable subject mappings and scoped deployment grants
in [native gateway sign-in](../../docs/operations/oidc.md). Never add
a client secret to this public file. Application bindings cannot select
an issuer. The JavaScript is identical for local and federated builds.

The provider controls authentication methods including passkeys and email
codes. The browser uses the shared OIDC SDK, keeps the session in memory
and reports unconfirmed revocation. Provider logout is separate. The local
SDK server accepts synthetic sessions only. An OIDC deployment uses the
native gateway and has no fallback to invitations. The browser fixture
exercises login and denied access, with no deployment grants. Successful
federated business access still requires an integrated deployment test.

## Record tables

A workspace can offer up to 12 configured tasks. For a navigable table the
signed row ID, task rowId, inputOutput and capability must agree. Duplicate
row IDs remain read-only. Use inlineActions only for decision tasks with
no separate document review or message input. The configured label must
match a signed cell and the task's signed Card title. These are consistency
checks for fixed offers. A live queue still needs a signed record and
assignment reference with current revision checks.
The panel requests the task's signed presentation on demand. Its actions
remain subject to current gateway grants and revision checks. A badge
requires an exact signed cell value and a configured column and tone.
detail.recordPageSize selects 2–100 rows per page for navigable tables.
Pagination is local to the supplied rows. Independent positions last for
the session and are bounded to 16 table snapshots. This does not implement
streaming, sorting, filtering or server-side paging.

For a multi-step inline task, optional `stages` maps an issued action ID to
a short `title` and a `detail` hint. Use at most one hint per active decision.
These hints are workspace copy. They cannot grant access, supply verified
evidence or determine an outcome. The signed flow declares each wait and
the server issues the permitted actions. Both detail and inline controls
follow the same execution. On reopen the panel checks the active revision
before showing the next stage. On completion the configured `replyOutput`
supplies the row label. The browser retains references within one workspace
session. A persistent cross-session inbox requires a live assignment and
record revision binding.

## Separate reviewers in a local fixture

An optional `assignedInbox` lets another local participant open a filtered
RecordTable and review a signed action. The [Travel workspace](../../examples/travel/workspace.json)
shows the JSON for a queue, a detail card and a pair of KPI totals. Each
item names an existing, deterministic execution, its matching row and an
integer amount. The builder checks the row order, rejects duplicate IDs,
limits the directory to 24 entries and rejects this option for OIDC sites.
Use only public synthetic labels and amounts. Anyone who can load the
workspace can inspect them.

The inbox checks the supplied execution IDs together. The gateway returns
only current authorized actions. Older local gateways reject the plural
request with HTTP 400, so the inbox falls back to individual reads only
for that status. This lookup cannot discover unlisted assignments.

The reviewer needs a distinct identity and a delivery grant. The gateway
checks the tenant, current subscription, signed action, actor and revision
for every decision. Refreshing the list asks the gateway for current offers.
The reviewer cannot use this view to read a passenger's execution output
or resume a case on their behalf. A successful delivery makes the case
runnable. The original participant can reopen the task to continue.
Pair `waitingLabel` with `waitingSubscription` on a restorable inline task.
The label applies only to that subscription when the execution reports no failure.

This directory does not discover arbitrary new cases or confidential
records. Those require a server-side assignment index with scoped reads.

## Actions beneath a summary

Add `detail.afterSummary` to a workspace to place current tasks immediately after its signed presentation. For example, an invoice workspace with a configured review task can use this section.

```json
{
  "component": "ActionSection@1",
  "title": "Invoice actions",
  "refresh": "Refresh invoice",
  "empty": "No approval is due.",
  "refreshOnReturn": true
}
```

The workspace binds the current read revision to offers from `detail.tasks`. Opening an offer starts its existing review or confirmation. The presentation cannot create an offer. History and mismatched revisions never receive the current controls. Optional refresh on tab return repeats an idle read, preserving open forms, drafts and selected files. Leave the section out for toolbar actions or inline record tables.

When `submissionRequestOutput` is configured, supply `upload` in the section. See the [complete JSON example](../../examples/house-buying/portfolio/workspace.json). A request maps to a descriptive label, never a grant. The current submission route accepts a nonempty PMD up to 256 KiB. Selecting a file leaves it local until the user submits it. Webchat checks the returned size and digest. A signed review of an assigned revision keeps its own exact-file checks.

Build the SDK before running `embed/build-workspace.mjs`. The builder rejects unsupported section versions, unknown controls, duplicate request labels for the same identifier, and configurations that mix this section with inline row actions or inbox-only mode.
