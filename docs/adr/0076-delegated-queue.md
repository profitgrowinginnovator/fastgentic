# 0076 · Delegated work on one case

Proposed for independent review under PC-17.

## Decision

Keep the existing workforce provider as the only queue owner. One
operator-authorised instruction binds an exact tenant, controller, subject
and list of worker principals with reviewed policy digests. The operator
grants each principal access separately. User input never selects a
principal or constructs a grant. Support one to eight distinct workers
so two competing firms and an unrelated single-team review can use the
same command. Require a separate activation grant and worker grant bound
to the exact instruction. No worker acquires permission to vote, approve,
sign, move funds, assign itself a human task or read another queue.

Use an optimistic revision on start, pause and resume. A firm can revoke
its own case clearance through the directory. Recheck live directory,
tenant, role, firm, policy, current evidence, case, task revision and
capacity inside the same immediate transaction before disclosing work.
A worker cannot be the requester. A paused instruction cannot issue new
work. Preserve release pins and prior task records on restart.

Reserve each eligible revision once per mandate and worker before model
dispatch. The bound execution can recover its input by the same request
key. Other deliveries cannot take the same task revision. A superseded
document, revoked member, stale decision, paused mandate, failed worker
or uncertain external effect requires reconciliation. Never turn a model
response into a human decision. Existing human review remains available.

## Verification

Exercise independent firms and an unrelated review through the real
provider. Test denied, revoked, concurrent, replayed and stale input,
including pause across restart and a later request on the same case.
Production integration requires durable event delivery from the signed
workload and a second independent grant check before recording advice.
A browser loop, a privileged launch identity or an automatic vote would
violate the decision. No ABI or kernel impersonation change is authorised.

## Control boundary after architecture review

The first increment records only activation and pause. It confers no
evidence, task, claim or decision access. Use the existing receipt table
with a reserved prefix and a zero-padded generation, so upgraded databases
require no schema change. Tenant, controller, case, expiry, release digest
and sorted worker bindings form one immutable instruction. A worker binding
contains its configured actor, firm and policy digest. Each firm issues
a separate grant to its own worker for that exact instruction. The provider
never creates credentials. Only an authenticated controller can append a
transition. A worker checks the current generation and its own active
directory membership without seeing the other worker's tasks.

Before enabling autonomous pickup, require one reservation globally per
task revision. Bind it to the original execution, worker, request, task
binding, policy, release and active generation. Count reservations in
capacity and exclude service identities from human assignment. Authenticate
original versions and hashes independently of the preview. A new
generation cannot revive a prior reservation. The host must supply trusted
release provenance and dispatch new work as distinct service principals.
These are prerequisites to live processing, outside the control command.

### Separation of service and human identities

Direct requests must match the directory's enrolled instruction, including
when the caller holds another correctly formatted grant. The activation
directory admits service principals only without human roles or human
qualifications. Both legacy offer assignment and the work inbox require
human qualifications. Check this exclusion during enrollment, start,
resume and worker access. Pausing an existing generation remains possible
after a worker loses clearance. Future service eligibility must be checked
against its own signed policy without borrowing a human qualification.
