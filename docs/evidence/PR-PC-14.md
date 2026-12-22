# PC-14 performance qualification

On 22 December 2026 the owner approved parallel implementation and
benchmarking on `pc/14-performance`, starting at the provisional PC-13
revision `6edae1bbfb74d7b3c174db7578539801ba7f0ed821569f4aefe00ec08064a329`.
Acceptance requires independent PC-13 acceptance and a rerun on that base.
This scope includes the native benchmark and runtime. It excludes frontend
changes, deployment, merge and publication.

The development harness comes from PR #75 at
`e6fe9f882337b218d923747bdda576a95af38db763f3ac04a6b13bf741092d0f`
with the PC-00 observations patch. Its original lock no longer resolves
with the current kernel. Following PC-01, seed the isolated lock from the
workspace lock, resolve offline and retain the result. This keeps the
product dependency graph separate. The historical baseline in the harness
is retained only for provenance.
