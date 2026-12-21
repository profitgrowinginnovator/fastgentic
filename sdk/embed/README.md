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
