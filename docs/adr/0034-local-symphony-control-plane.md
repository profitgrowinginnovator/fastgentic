# ADR 0034 — Local Symphony control plane

RD-0 uses the pinned Symphony scheduler for development work. The Rust
admission wrapper owns exact-brief admission, attempt accounting, and durable
App Server reservations. The public GitHub Issues reader is a loopback HTTPS
helper using Node's standard library. It projects only registered public issues
and has no GitHub credential or write route. Its bounded cache carries tracker
observations. The persisted controller snapshot grants admission and revocation.

The operator owns GitHub mutations and verifies any worker patch before
committing or publishing. Review, hosted checks, landing authority and release
authority are distinct. The disposable hosted CI and review test uses the
approved draft PR 43 and never merges it.

On 14 December 2026 the owner approved verified controller reconciliation for
an interrupted worker on the Mac. An abnormal lease stays held until the
controller has verified the worktree and its processes, including detached
tools. The App Server's process group only verifies its own scope.

The owner requested RD-1 immediately after qualification. Integrate the
accepted RD-0 packet into the local redesign branch and base the isolated
RD-1 worktree on that exact integration. This local stack carries no protected
merge, release, deployment or further milestone authority. Protected landing
still requires the normal approvals and checks.
