# @fastgentic/react

Wrap FastgenticAssistant with FastgenticProvider. Supply the endpoint and getAccessToken to the provider and a request callback returning threadId, runId and text to the assistant. A button click initiates the request.

Internal qualification build. Distribution terms and npm publication are pending owner review.

### Presentation schemas

Import `presentationSchemas` from `@fastgentic/react/schemas` for the JSON Schema of `RecordDetail@1`, `TaskActions@1` and `DateNegotiator@1`. Select a schema by its exact component identifier. The renderer also checks unique field and action bindings and rejects unsupported specifications. Supply only the current authenticated session's action handlers. Dates use positive integer days in the application's calendar; a zero in the record denotes a pending proposal or agreement.
