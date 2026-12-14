# ADR 0035 — Adopt the declarative platform boundary and retire examples safely

Status: proposed for RD-1. Implementation follows the redesign dependency graph.

## Decision

Fastgentic's permanent platform boundary is the five-abstraction model:
Application, Capability, Execution, Provider and Adapter. An application is a
declarative JSON definition compiled into a signed, versioned WASM artifact.
Mutable records, files, indexes, checkpoints, credentials and private keys stay
outside that artifact. A persistent runtime exposes one logical authenticated
gateway, while adapters and providers may be separately instantiated for trust
or operational isolation. The shared JSON-render catalogue is the presentation
boundary; application-specific React, CSS, gateways, SQL glue, launchers and
business decisions are not an alternative implementation of a standard app.

The artifact lifecycle is validate → resolve/lock → compose → round-trip verify
→ sign → admit/activate → pin executions → retain old versions → explicitly
rollback or migrate. The host authorizes every invocation, effect, artifact and
UI action. A signed artifact is trusted code, not proof that its behavior is
safe; policy, identity, resource and tenant checks remain mandatory.

## Compatibility

Retain the qualified PR-20 model, configuration, value-secret, signing-key and
policy-index boundaries as reusable providers and adapters. [Addendum
4](../evidence/pr20-add/addendum-4-acceptance.md) qualified workload JWT and
multiprocess cache coherence. [Addendum 5](../evidence/pr20-add/addendum-5-acceptance.md)
qualified signed streaming, tool workflows and private continuations for the
operator-installed adapter. Cloud KMS, live cloud deployment, Windows private
storage and further prepared website platforms require separate qualification.
Existing signed artifacts and in-flight executions retain digest and contract
pins until a reviewed migration proves compatibility and recovery.

## Migration and deletion scope

RD-1 aligns the constitution and checks it in CI. Later milestones can retire
the scoped candidates after satisfying the criteria in the
[implementation roadmap](../../IMPLEMENTATION.md).

- example-specific JSX/HTML and relay/supervision scripts may be removed only
  after an equivalent JSON definition works through the unchanged renderer and
  gateway, with authorization, restart/recovery and visual evidence;
- Python release/qualification and historical example tools may be removed only
  after scoped Rust replacements reproduce their security and release gates;
- completed briefs, evidence, signed artifacts and rollback inputs are retained.

Only the repository owner can approve deletion outside that scope. When a
replacement fails a gate, keep the existing path and record the responsible
owner, issue and exit criterion.

## Operational boundary

Transient Symphony, CI, runner, release and deployment procedures belong in
`docs/operations/` and the active brief, not in the permanent constitution.
Permanent documents state the gates and authority; the operations record holds
tool versions, commands, runner assumptions, resource limits and current
qualification evidence. Moving a procedure must not remove a required gate or
change protected-merge, signing, deployment or publication authority.

## Consequences

Future capability, provider and adapter work must be reusable without host or
compiler branches and must prove the unchanged frontend/gateway contract. The
repository temporarily contains historical example and qualification paths,
which is deliberate migration complexity with named exit criteria rather than
a second permanent product architecture.
