# Execution lifecycle

Retain the execution ID returned from an invocation when the user needs to continue the same work. A completed execution returns its output. A waiting execution identifies its subscription. In the delegated lookup example, the parent waits until the child completes, and then resumes to produce its own output.

React hooks abort their transport on unmount or client replacement and ignore stale completions. Aborting the HTTP request ends observation. The durable execution can still be active on the server. A failed connection may have delivered its POST, so the SDK does not automatically submit it again.

The embedded SQLite profile implements history(execution, after) and subscribe(execution, {after, signal}). A page contains the current snapshot, up to sixteen events, a cursor, more and reset. Store the execution ID and its last accepted cursor in the host application's account-scoped storage. On reconnect pass that cursor back. An expired or unrelated cursor returns reset with the current snapshot and its cursor. Both are read in one transaction. Read-only subscriptions back off on transient failures; actions always require explicit submission. Snapshot readers use a read-only WASI preopen and fail closed if a recovery journal is present.

Use the workspace executionId and onExecution props when the host owns persistence. After reauthentication the Restore action retrieves the saved execution without advancing it. The mobile simulation exercises a reload using an execution ID scoped to its single synthetic account. Production apps own credential storage, account switching and their operating-system lifecycle. [Read-only isolation](../evidence/pr-14/history-readonly.log) · [Mobile recovery](../evidence/pr-14/mobile-restore.log)
