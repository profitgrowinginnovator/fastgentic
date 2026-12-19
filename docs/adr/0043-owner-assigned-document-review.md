# 0043. Owner-assigned document review

Status: Proposed

A signed Flow human choice may use `$actor` as an assignee. It resolves
to the authenticated execution actor. This setting is incompatible with
the independent-review flag. Existing literal assignees remain valid
for independent human work.

The house-buying review capability first resolves the current
document, revision and reviewer assignment through the system of record.
The gateway issues an event reference tied to the waiting execution,
application digest and execution revision. The signed workflow
records receipt only if the same reviewer still holds the task and
document grant and the exact publication digest remains current.
The private write capability is called by the workflow and omitted
from gateway public aliases.

This action records a review receipt. Independent legal approval,
document signing and release authority retain their own requirements.
