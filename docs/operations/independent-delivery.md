# Running independent deliveries

For the version 2 candidate, follow [the application publishing guide](self-describing-demos.md#publish-independently). Verify the installed runtime supports discovery before publishing. Local protocol fixtures do not establish public availability.

Choose the smallest run that proves what you want to ship. The commands
below apply after the workflows reach the default branch. Treat each
publication as a separate authorization.

| Change | What runs | Evidence to check |
|---|---|---|
| Markdown or documentation screenshots only | Documentation and change selection, credential scan | Local links, anchors, images, signed install and paired demo commands |
| React Native or shared native inputs | Hosted native starter on relevant PRs | Device jobs for Android and iOS |
| Example on main | One **Deliver one example** run per affected catalogue ID | Build stamp, journey, signed receipt and public clean install |
| Experimental CLI | **Build fastgentic-dev**, then **Publish fastgentic-dev** | Selected platform, commit, run and signed asset |
| New release version on main | **Publish Fastgentic** | Six signed binaries on a GitHub prerelease |
| Stable CLI | **Promote a signed preview** | Same-head preview, isolated production fixture, packaging and registry |

## What a pull request runs

Most PRs start one repository workflow. Its Linux job selects checks using
both sides of renames. A demo JSON edit gets syntax validation and a
credential scan, then a separate journey on main. SDK-only TypeScript
edits get SDK tests. Changes to native inputs also start mobile testing.
Runtime changes run Rust checks. Lock and package changes get dependency
audits, and scheduled runs repeat full checks. Unknown inputs and invalid
diffs select the broad path. GitHub can independently require code scanning.

Run the standalone installer, native model, cache and mobile workflows
manually to rehearse workflow edits. Six-platform model checks run on main
for model inputs. Native installation, ingress and Windows checks run on
a release or explicit rehearsal. The public CLI workflow checks both
the installed release and the candidate.

## Development builds

Use **Build fastgentic-dev** on main or a reviewed `dev/` branch. Linux x86-64
is the default. Select Apple Silicon explicitly to build for a Mac. Linux
prepares the P3 catalogue and ingress in parallel. The native job verifies
pinned engines, runs installer tests, exercises the packaged CLI and checks
the version. It has no release credentials or dependency on CodeQL, a full
audit, other native targets, device tests or the catalogue of demos.

```sh
gh workflow run dev-build.yml --ref dev/my-change -f target=x86_64-unknown-linux-gnu
gh run list --workflow dev-build.yml --limit 5
gh run view "$BUILD_RUN" --json headSha,headBranch,conclusion,number
```

Review the full source commit, including build scripts, and the job logs
before approving the development environment. The publisher verifies the
repository, workflow files, run, commit, installer job and artifact ID.
Use the **run ID** for dispatch. The **run number** sets the crate version.

```sh
gh workflow run dev-publish.yml --ref main -f build_run="$BUILD_RUN" -f commit="$REVIEWED_SHA"
cargo binstall --only-signed "fastgentic-dev@0.0.$RUN_NUMBER"
fastgentic-dev --version
```

Each version carries one native target. Pin the version for your platform.
Use disposable data. A development release has no production qualification.

Before enabling publication, configure the protected `development`
environment for main only with required reviewers. Provide a dedicated
Minisign Ed25519 key pair. Store the two-line unencrypted secret only as
`DEV_MINISIGN_SECRET_KEY` and the public base64 line as
`DEV_MINISIGN_PUBLIC_KEY`. Keep the stable secret scoped to `release`.
Bootstrap the first crate version with authorized registry ownership and
configure the crates.io trusted publisher for this repository, workflow
`dev-publish.yml` and environment `development`. Never use a stable token
to bootstrap CI. Keep the build workflow and reusable catalogue recipe in
sync with main. Disable the publisher if this isolation cannot be guaranteed.

## Examples and mobile

The [preparation guide](self-describing-demos.md) covers version 2 descriptors.
Their first delivery waits for a stable CLI with deployment discovery.
If main selects demos before that release, the dispatch summary lists the
deferred names. The first compatible promotion starts those deliveries.

For a demo-only update, bump the version in the affected demo.json and keep
the CLI version, installer preview and release retry marker unchanged. For
example, Review Desk 0.5.4 targets Fastgentic 0.5.3. Run the
[example selector](ci-impact.md#verify-routing) before merging. Shared
inputs can select multiple demos without starting a CLI release.

Pull requests that change a restartable workspace run a read-only
Linux check per selected example. These jobs compare the demo manifest,
installed services, participants, action bindings and grants with the
browser scenario. They run independently without a release environment
or credentials. The checks are separate from signed qualification.
Documentation-only changes skip them.

Network and Travel declare their active JSON inputs explicitly. Changes
to retired workers, launchers and SQL fixtures do not select a delivery.
Before merging manifests with `record-migrations` or guided model setup,
verify that the signed stable CLI supports `demo check-manifest` and accepts
the exact manifest. A draft runtime PR alone cannot satisfy this gate.

The main push selector reads [the catalogue](../../scripts/demos/catalog.json).
A change to two independent examples produces two workflow runs. Shared
inputs can select more. Changing only the CLI version or release marker selects none. The dispatch job confirms
submission only. Inspect each downstream run by its example name and SHA.

```sh
gh run list --workflow example.yml --limit 12
gh workflow run example.yml --ref main -f demo=review-desk -f source="$REVIEWED_SHA"
gh workflow run example.yml --ref main -f demo=network -f source="$REVIEWED_SHA"
gh workflow run example.yml --ref main -f demo=travel -f source="$REVIEWED_SHA"
gh workflow run hosted-mobile.yml --ref "$BRANCH" -f scope=android
```

The example command signs and publishes on success. During the independent portable demo rollout, the legacy property, Travel and Explorer demos retain their historical snapshots outside active delivery. After the example workflow update, each active example runs on Ubuntu with the signed stable CLI. The signed example index at `@published` resolves its own immutable commit. A release of the CLI does not advance the example index. Keep native programs in the signed installation. Package only WASM, web assets, declarations, notices and synthetic fixtures. The shared
publication job queues writes to the same signed history. A failed journey
leaves unrelated examples free to publish. Real device tests live in
`hosted-mobile.yml`. Shared SDK unit tests and CLI consumer checks remain
separate from simulator and emulator jobs.

## Hosted inference

Set repository Actions variables `FASTGENTIC_RIG_URL` (an approved HTTPS
OpenAI-compatible base URL including the API prefix) and `FASTGENTIC_RIG_MODEL`
(a tool-capable model ID). For bearer authentication add the Actions secret
`FASTGENTIC_RIG_API_KEY` and set variable `FASTGENTIC_RIG_REQUIRE_KEY=true`
so a missing secret blocks the run. Leave the key and requirement unset
for an anonymous endpoint. Never put credentials in the URL. Only use a
provider approved for the synthetic documents and inference costs.

On main, the assisted example reads the model scope from its reviewed
catalogue binding. A fresh journey runs for every remote qualification.
The adapter alone reads the private project. The job removes it after use.
The browser, signed manifest, build and receipt never receive key material.
Local inference keeps
the pinned model and its memory check when no hosted settings are present.

For a local opt-in set `FASTGENTIC_RIG_DEMO=house-buying-assisted`,
`FASTGENTIC_RIG_SERVER=models`, URL and model as above before preparing
and running. For authentication set `FASTGENTIC_RIG_SECRET_PROJECT` to
the absolute path of a private Fastgentic development project containing
`api_key` in project `purchase`, environment `local`, application
`firm_advice`, tenant `local`. Start a new case to change endpoints,
model or authentication mode. Keep private projects outside the checkout.
See [secret sources](../configuration-and-secrets.md#github-actions-secret-input).

## Native preview and stable promotion

A version push or reviewed release retry builds the six native targets. CodeQL and an exact current head are required before signing the preview. Promote the successful preview on the same main commit while its original binary artifacts are available (seven days). Example workflows have their own signatures and acceptance checks. No example run is an input to CLI promotion.

```sh
gh workflow run production.yml --ref main -f preview_run="$PREVIEW_RUN"
```

Promotion requires stable release approval, a ready production
operator and the stable crates.io trusted publisher configured for
`production.yml` and environment `release`. Coordinate that change after
any in-flight release using the old publisher finishes. Promotion compares
the six signed public assets with the qualified originals and checks the
isolated image and Linux packaging before registry publication.

## Activation and recovery

1. Check the required Rust and CLI, SDK and Security audit contexts on both
   documentation and mixed PRs. Repository-managed CodeQL may run separately.
   Verify workflow dispatch permission and environment protections before rollout.
2. Rehearse a development build, two independent example runs and a native
   preview. Confirm artifact identities, queue behavior and the absence of
   unexpected device jobs. Keep the registry publishers disabled until the
   corresponding authorization and setup are complete.
3. Inspect completed effects before a retry. For an unallocated runner,
   confirm there were no steps or uploads and rerun just that job with
   `gh run rerun --job "$JOB_ID"`. Recheck the run attempt and operator
   authorization. An older workflow keeps its original graph.
4. For partial publication verify the tag, exact commit, bytes, signatures
   and registry checksum. Stop on disagreement. The development publisher
   checks existing immutable assets. Stable promotion can resume after a
   matching registry upload. Prefer a new reviewed version for changed bytes.
5. To halt rollout disable the affected dispatch or publisher, preserve
   signed history and revert the workflow revision through review. Restore
   trusted publisher settings only after confirming the intended workflow.
   Never move a published tag to repair a release.

## One-time independent Review Desk exercise

[ADR 0075](../adr/0075-independent-demo-origin.md) enrolls one public
source. Compare the eight JSON inputs with the controller checkout before
requesting publication. Use a clean checkout and GitHub CLI read access.

```sh
export FASTGENTIC_INDEPENDENT_COMMIT=$(jq -er .commit scripts/demos/independent-origin.json)
cargo run --locked -p fastgentic-distribution -- --only-demo review-desk check-independent-origin
```

After review and merge, provision a dedicated GitHub App installed only on
the enrolled destination with Contents write access. Put its ID in release
environment variable FASTGENTIC_QUALIFICATION_APP_ID and its private key
in release environment secret FASTGENTIC_QUALIFICATION_APP_KEY. Keep the
signing key on the controller. Never copy it into the demo repository.

With separate publication authorization, dispatch Deliver one example on
main with demo set to review-desk, source set to the reviewed Fastgentic
main SHA and independent_commit set to the verified external SHA. Leave
independent_commit empty for ordinary delivery. An independent run must
complete all stages in one attempt. If interrupted, inspect the destination
and receipts first. An existing publication branch blocks replay.

Compare the signed envelope, source and controller commits, platform receipts
and installed hashes across GitHub, mirror and offline preparation. Exercise
interrupted update and pinned resume. Remove the App installation and its
environment credentials, then confirm denial and pinned offline use.

### Diagnose release credentials

Configure the credentials on the controller repository under Settings →
Environments → release. Limit deployments to the branch named main.
The separate non-main publication rehearsal cannot use this environment
under that policy. Do not widen access to troubleshoot a failed run.

Use the GitHub App's numeric App ID for the variable. The repository ID
and installation ID identify different objects. Under account settings,
open Developer settings → GitHub Apps → Edit → Credentials → Key pairs.
Generate a new key and save the complete downloaded PEM as the environment
secret. Never put it in a workflow input, repository file or job log.
Check the installation explicitly lists only fastgentic-demo-qualification
with Contents write and Metadata read. Request read access for sealing
and write access only for publishing.

A missing signer is a separate issue from destination authentication.
Keep MINISIGN_SECRET_KEY and FASTGENTIC_QUALIFICATION_APP_KEY out of
workflow_call.secrets. Declare both protected jobs directly in example.yml.
The reusable jobs received empty credentials despite release deployment
records in runs 51792970531 and 51793132005. The model
credential is passed separately. If the initial check fails, verify the
environment names, selected branch and workflow declarations before
rotating any key. A credential presence check cannot prove key validity.

### Recheck an existing independent publication

Run **Verify published independent demo** on main. It reads the enrolled
commit and demo from scripts/demos/independent-origin.json, installs the
signed stable CLI and runs public-smoke with checkout access disabled.
It needs no release environment or destination writer. It cannot sign,
publish or change the previous workflow result. A consumer failure after
publication can be investigated this way without repeating the write.
The qualification App was uninstalled after the December 2026 exercise.
Keep that writer disabled for consumer checks.
