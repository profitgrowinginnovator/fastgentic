# Preparing self-describing demos

**Proposed interface for [PC-15.5](../../prs/PRs/PC-15.5-self-describing-applications.md).** These examples define expected behavior for implementation and tests. For currently available commands see the [demo guide](../../README.md#try-a-demo).

## Choose a source

Start with one JSON descriptor. This example assumes the signed application is beside the file. Replace the digest placeholder with the published SHA-256. The trusted publisher must authenticate the binding between the descriptor and artifact.

```json
{
  "schema_version": 2,
  "id": "travel",
  "version": "1.0.0",
  "application": {
    "source": "./travel.wasm",
    "sha256": "<digest>"
  }
}
```

For a downloadable component, use a source such as `github:organisation/apps@v1.0.0:travel/travel.wasm`. A relative path in a GitHub descriptor resolves within the same pinned repository revision. A local descriptor can also reference a remote release. Only the operator can select an authorized local replacement matching the verified digest.

## Inspect before preparing

```sh
fastgentic demo describe ./demo.json --json
fastgentic demo describe github:organisation/apps@v1.0.0:travel/demo.json --json
fastgentic demo prepare ./demo.json --write-template settings.json
```

Inspect the resolved versions, capabilities, settings schema and missing requirements. Templates contain safe defaults and empty placeholders, never stored values. Refuse to overwrite an existing file by default. For an application with no inputs, emit empty config and secrets objects and skip prompts.

For example, a selected Rig provider might describe these fields inside its WASM response. The keys are illustrative and belong to that provider.

```json
{
  "schema_version": 2,
  "config": {
    "model_endpoint": {"type": "string", "required": true},
    "model_name": {"type": "string", "required": true},
    "authenticated": {"type": "boolean", "required": true},
    "language": {"type": "string", "required": false, "default": "en"}
  },
  "secrets": {
    "model_api_key": {"required_when": {"authenticated": true}}
  }
}
```

The corresponding fillable settings file would look like this.

```json
{
  "config": {
    "model_endpoint": null,
    "model_name": null,
    "authenticated": null,
    "language": "en"
  },
  "secrets": {
    "model_api_key": null
  }
}
```

Use a configured Ollama endpoint and installed model locally when selected. For a hosted route supply the operator-approved endpoint and model, and use a scoped reference such as `{"ref":"inference/api-key"}` when required. An authentication setting cannot override a provider or operator requirement. Keep raw credentials out of files under version control. Prefer a protected input stream for one-time imports.

## Validate and run

```sh
fastgentic demo prepare ./demo.json --settings settings.json --validate-only
fastgentic demo prepare ./demo.json --settings settings.json --non-interactive
fastgentic demo run travel
```

Interactive preparation uses `fastgentic demo prepare ./demo.json` and asks for unresolved mandatory values. Offer optional inputs with a skip choice. A null placeholder is unset. Explicit false and zero are values. Validate empty strings against the field constraints. Apply valid explicit inputs before compatible saved settings and declared defaults, subject to operator policy. Never silently replace an invalid explicit input.

For automation, inject a protected JSON stream through standard input. A CI secret file supplied by the runner is one possible source.

```sh
fastgentic demo prepare github:organisation/apps@v1.0.0:travel/demo.json \
  --settings - --non-interactive < "$PROTECTED_SETTINGS_FILE"
```

Expect a nonzero exit and redacted field diagnostics on invalid input. Correct the settings or provider grant and validate again. If verification fails, check the trusted publisher and pinned revision. Preserve the previous prepared version and its data until recovery succeeds. Never disable verification or repeat an uncertain business effect.

## Publish independently

Change the application source JSON, rebuild and sign its WASM when necessary, then publish the updated descriptor and immutable artifacts. Verify the install with the supported released runtime. Follow [independent delivery](independent-delivery.md) for versioning and qualification. New native capabilities require their own runtime qualification. Compatible application updates leave the CLI version and release triggers alone.
