# 68. Independent delivery workflows

The owner approved implementing independent delivery on 23 December 2026.
Rollout, publisher registration and publication remain separate decisions.

A missing production machine or a busy Mac can hold up work on unrelated
products. Make each delivery request identify one product, its revision and
its evidence. Keep the release checks at the boundary where they matter.

* A verified documentation-only change gets static documentation checks and
  a credential scan. Ambiguous comparisons keep code checks. Keep existing
  required check names and repository security policy.
* A development installer has a different crate name, version sequence, key,
  release tag, environment, executable and local cache. A read-only build
  can exercise a reviewed development branch. A trusted main workflow signs
  the resulting bytes without running the downloaded installer. Only this
  experimental channel can publish without the stable release checks.
* Each affected example receives a separate Actions run. A catalogue entry
  owns its build inputs, native requirements and journey. One scoped proof
  cannot satisfy the whole-catalogue gate. Serialize writes to the shared
  signed publication history and verify the current head again at publication.
* Keep real iOS and Android jobs in the mobile workflow. Share deterministic
  Linux preparation across native targets within a build. Require six
  qualified installers for the signed GitHub preview. Require separate
  whole-catalogue and production evidence before promoting the same bytes.
  A preview can appear before its corresponding examples are available.

See [delivery operations](../operations/independent-delivery.md) for activation,
recovery and how to distinguish a successful dispatch from a successful release.
There is no change to the business JSON, runtime ABI or production access.

## Reviewed main and hosted model inputs

A scoped Actions import reuses development secret administration and
the native Rig adapter. Only the trusted workflow maps a value. A demo
cannot choose an environment variable or authorize a provider. The
operator selects the endpoint and model for one demo and server. Reuse
of credentials follows the signed adapter scope and explicit handle.
Session pins and qualification identities bind the endpoint, model and
authentication mode. A hosted service can silently change weights, so
the qualification always runs again. Local packages retain signed model
digests. The historical property package leaves active delivery while
its signed history and migration obligations remain intact.

Keep mobile, release and model matrices out of unrelated PRs. Scope
selection keeps the three repository-required contexts, scheduled full
audits and release gates. A failed comparison selects broad checks.
