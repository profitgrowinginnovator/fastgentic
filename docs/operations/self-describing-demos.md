# Preparing self-describing demos

The [stable CLI 0.5.4](https://github.com/profitgrowinginnovator/fastgentic/releases/tag/v0.5.4) supports `fastgentic demo describe`. Check the installed CLI with `fastgentic --version` and confirm the command is available with `fastgentic demo describe --help`. CLI and demo releases are independent. A new CLI can resolve an older package through `@published`. Existing signed version 1 installations keep their original manifest reader and pins. They cannot generate version 2 settings.

## Choose a source

Choose one [descriptor](../demos/descriptor.schema.json). The [review desk](../../examples/review-desk/demo.json) uses a relative WASM path. A publisher can provide a fixed SHA-256 or use `"sha256":"publication"` to resolve the digest from the authenticated inventory. The signed envelope must bind the exact descriptor bytes, immutable source commit, repository, platform, artifact paths, sizes and digests. A digest alone grants no trust.

If `check-manifest` succeeds but `describe` reports a missing file, check the signed envelope and artifact layout first. For local use, place the signed envelope in `demo.json.publication.json` beside `demo.json` and unpack the authenticated artifacts under that directory using their original relative paths. A source checkout alone is insufficient. Paths cannot traverse symlinks. For GitHub, use a commit, a branch or the signed `published` index. A relative reference uses the selected publication. An explicit GitHub component reference must name the same repository and resolved commit. Cross-origin downloads and unverified local overrides are unsupported.

## Inspect before preparing

Use `fastgentic demo check-manifest ./demo.json` for a bounded local syntax
check without network access. Version 2 compatibility requires inspecting the
signed application. Preparation verifies the publication and its files before
installation. An unsupported requirement stops preparation.

```sh
fastgentic demo describe ./demo.json --json
fastgentic demo prepare ./demo.json --write-template settings.json
fastgentic demo prepare ./demo.json --settings settings.json --validate-only
fastgentic demo prepare ./demo.json --settings settings.json --non-interactive --yes
```

Description returns the root WASM digest, a dependency map keyed by verified digest, the signed scope, requirements, model prerequisites, installation digest and a JSON Schema for normalized settings. The `components.input_owners` map identifies the declaring WASM digest for each key such as `config.inference` or `secrets.api_key`. Each key has one owner. The schema derives field titles from stable keys and includes the publisher's field descriptions. Inspection uses the application exports without invoking business steps. Templates are new owner-only files. They contain unconditional public defaults and null placeholders. Conditional defaults are applied after selection, so changing a provider in the template cannot activate another provider’s default credential requirement. No values are read from stored credentials. A demo with no settings emits `{"config":{},"secrets":{}}`. Validation checks inputs and scoped references without installing or starting a service. It also reads the authenticated service configuration, workspace recipe and profile when present. Validation and startup use the same typed recipe parser. The recipe must use schema version 1, fit within 4 MiB and set validity between 600 and 14,400 seconds. Remote validation charges these downloads against the same budget as WASM inspection. The ordered migrations must match the application declaration and each history must start at version 1 with no gaps or duplicates. Validation leaves the database untouched. It cannot detect conflicts in existing records, establish endpoint reachability or prove a model works.

For a workspace with an MCP protocol receiver, the signed package must set
`requires_supervised_mcp` to true in the session recipe. Preparation checks
this requirement against the authenticated service configurations. Earlier
CLI builds reject the unknown recipe field. Use the matching CLI and guest
build before publishing the package. Keep the generated peer connection
file private to the outbound client.

Without a settings file, use a private terminal to answer prompts. Press Enter to skip an optional secret. A conditional field is prompted only when its condition applies. Null and omission leave a field unset. Explicit false and zero are values. Empty strings, duplicate keys and unknown fields fail validation. Supply settings again on reprepare. The CLI does not silently reuse previously supplied keys. Use `--yes` only after reviewing download sizes and model licences.

## Configure inference

Run preparation again to change the endpoint or key. A new endpoint does
not inherit the old credential. Noninteractive preparation requires all
mandatory inputs up front.

For the assisted sale, choose local Ollama explicitly with `{"config":{"inference":"ollama"},"secrets":{}}`. The pinned model needs a working Ollama installation. Hosted inference is required when CI or GITHUB_ACTIONS is set. Remove hosted settings and credentials when selecting Ollama locally. Set the approved endpoint and model explicitly. A hosted example using a scoped credential reference is shown below.

```json
{
  "config": {
    "inference": "hosted",
    "model_endpoint": "https://models.example.org/v1",
    "model_name": "approved-model",
    "authenticated": true
  },
  "secrets": {"api_key": {"ref": "api_key"}}
}
```

The project must already contain a matching local development secret in the scope shown by `describe`. The adapter must use that same scope. An unauthenticated endpoint requires explicit false and no key. A reference is rechecked at launch. Avoid putting raw keys in files, command arguments, shell history, URLs or source control.

After publication a runner can inject a protected JSON document through stdin. The project option applies to references. Omit it for a one-time private import where the secret value is a string. Never print the document.

```sh
source=github:profitgrowinginnovator/fastgentic@published:examples/house-buying-assisted/demo.json
fastgentic demo describe "$source" --json
fastgentic demo prepare "$source" --settings - --non-interactive --yes \
  --secret-project "$PRIVATE_PROJECT" < "$PROTECTED_SETTINGS_FILE"
fastgentic demo run house-buying-assisted
```

## Cache and recovery

Switching from hosted inference to Ollama requires the pinned local model collection. A cached application alone cannot supply it. If cache-only preparation reports a missing file, prepare from the original signed GitHub source with the local settings and review the model licence and download size. Once that succeeds, retry cache-only preparation with those settings.

Use `fastgentic demo versions review-desk` to find the installation digest. For an unexpired publication, recheck the installed artifacts and prepare without contacting GitHub.

```sh
fastgentic demo prepare "cache:review-desk@$INSTALLATION_DIGEST" --non-interactive --yes
fastgentic demo run review-desk --version "$INSTALLATION_DIGEST"
```

Concurrent prepares of one demo serialize or report that another prepare is active. Retry a rejected attempt after the first finishes. A moving source cannot replace a newer installation with an older signed publication. Selecting a verified cache digest explicitly restores that installation without reducing the highest accepted publication sequence.

Run and doctor recheck installed bytes. A running session pins its release and private settings generation. Use `demo sessions` and `demo run ID --resume SESSION_ID` for unfinished cases. Reverting the selection does not undo record migrations or external effects. Restore compatible data from a verified backup if required. Never replay an effect with an unknown outcome. If verification fails, check the original signed source, expiration, file permissions, grants and model cache before retrying. Preserve the last working installation.

## Declare record migrations

For a workspace that needs initial schema changes, set `requires` to
`["record-migrations"]` in the launch input. Put the ordered list of one
to eight record migration plans in `deployment.record_migrations` in the
root application input. Each namespace can occur once. Set the operation
to `{"op":"migrate","dry_run":false}`. Use literal values. The builder
copies the plans into the startup profile. Do not add a second list in
the workspace bindings. Inspect the plans under `components.record_migrations`
in the description and grant each reviewed plan only to the startup actor.

Preparation compares the declared order with the authenticated workspace
profile before activation. The operator runs migrations before invitations.
Each plan commits separately. If a later plan fails, keep the service
stopped and inspect the committed schema versions. Restore the matching
backup or correct the grant and retry the same signed history. Never edit
an applied migration in place.

## Publish independently

A publisher supplies the application definition, its deployment metadata and an installed-runtime launch plan. In this repository the [webchat builder](../../scripts/demos/webchat.mjs) takes the root and deployment from webchat.json and embeds launch.json into that root before compilation. The descriptor binds the SHA-256 of the compact serialized launch plan. Keep the field order and explicit empty actions and private ports of the [example plan](../../examples/review-desk/launch.json). Build-time inputs never substitute for WASM discovery at preparation.

A third-party repository can use the same publication layout under its own GitHub origin. It needs a signature from an already trusted publisher. The production CLI currently uses the packaged public key. The CLI does not enroll arbitrary third-party signing keys. Use an independently trusted test signer only in isolated tests.

Follow [independent delivery](independent-delivery.md) for signing, qualification and promotion. An application-only change selects affected catalogue entries and uses the installed CLI. A new native capability requires a separately qualified runtime release. Do not publish a version 2 descriptor until the compatible runtime has shipped.
