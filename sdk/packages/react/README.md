# @fastgentic/react

Wrap FastgenticAssistant with FastgenticProvider. Supply the endpoint and getAccessToken to the provider and a request callback returning threadId, runId and text to the assistant. A button click initiates the request.

Internal qualification build. Distribution terms and npm publication are pending owner review.

### Presentation schemas

Import `presentationSchemas` from `@fastgentic/react/schemas` for the JSON Schema of `RecordDetail@1`, `TaskActions@1` and `DateNegotiator@1`. Select a schema by its exact component identifier. The renderer also checks unique field and action bindings and rejects unsupported specifications. Supply only the current authenticated session's action handlers. Dates use positive integer days in the application's calendar; a zero in the record denotes a pending proposal or agreement.

`FastgenticExecutionDetail` accepts an `ExecutionDetail@1` presentation and a
redacted snapshot returned by the client's `inspectEffects` collector. Bind its
read callback to an authenticated history adapter; reauthorise every page and
honour cancellation with a bounded request deadline. Only journal identifiers,
targets and states are displayed. This component does not provide transport,
operator authority, model metrics or a business-success determination.

`FastgenticExecutionInspector` connects that view to the current
`FastgenticProvider` client. Pass `execution` and an `ExecutionDetail@1` spec.
It loads on mount, offers an explicit refresh, bounds each complete read to 30
seconds, and hides old data immediately when the client or execution changes.
Change the provider's credential callback identity when switching principals;
mutating credentials behind the same callback does not signal a principal change.
It requires the packaged loopback SDK profile's `/effects` observation route;
workspace-deployment profiles and secondary principals remain denied by the
existing observer restrictions. It does not poll or grant operator access.

A signed `ConversationTable` node uses the presentation's `conversation`
binding. Supply the authenticated client, the authorized conversation ID,
the digest from the gateway's presentation response, and a session generation
owned by the embedding app. Update the generation when the principal changes.
Routine credential refresh can retain the same generation. The table passes its
cursor to the gateway and compares every page with the expected release digest.
