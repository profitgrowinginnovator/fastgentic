# Local configuration and secrets

Give each application a named model profile and a scoped credential reference.
Keep ordinary settings easy to inspect and credential values out of commands,
application definitions and execution history.

These commands are implemented in the configuration/secrets development bundle;
the published 0.3.0 CLI predates them. Build this branch's CLI to try them:

```sh
cargo build --locked --bin fastgentic
FASTGENTIC_CLI="$(pwd)/target/debug/fastgentic"
mkdir local-settings-demo
cd local-settings-demo
```

The private-file backend is qualified on Unix. Windows returns an explicit
unsupported-platform error until its private-file ACL implementation is qualified.
This backend stores plaintext development secrets. It requires
`--local-development` and refuses `prod`, `production` and `staging` environments.

## Select your scope

Every operation selects a project, environment, application and tenant. These
shell helpers keep the example commands short:

```sh
fgconfig() {
  "$FASTGENTIC_CLI" --json --environment local config \
    --project-root . --project demo --application review --tenant firm-a \
    --local-development "$@"
}
fgsecret() {
  "$FASTGENTIC_CLI" --json --environment local secret \
    --project-root . --project demo --application review --tenant firm-a \
    --local-development "$@"
}
```

Without the explicit environment flag, selection is command-line flag, then
`FASTGENTIC_ENV`, then `fastgentic.json`'s `environment`, then `local`. Operator
selection never changes a signed worker's permissions. Runtime grants separately
authorize the actor, full scope, named keys and credential handles.

## Add and change settings

Configuration is non-secret JSON. Credential-designated fields such as passwords,
tokens and API keys are refused; a typed `secret_reference` is allowed.

```sh
fgconfig --layer platform add display.theme --value-json '"light"'
fgconfig --layer tenant-application add display.theme --value-json '"dark"'
fgconfig get display.theme
fgconfig list
fgconfig update display.theme --expected-version 1 --value-json '"system"'
fgconfig remove display.theme --expected-version 2
fgconfig get display.theme
fgconfig update display.theme --expected-version 3 --value-json '"dark"'
```

Resolution chooses tenant/application override, application default, environment
default, then platform default. `get` returns the selected source scope and
version. `list` shows records only in the selected layer. Choose `--layer
application`, `environment` or `platform` to administer those defaults.

Removal keeps a versioned tombstone: the second `get` above reports `removed`
instead of silently returning the platform's `light`. Update against version 3
restores the value at version 4. Add requires an absent key; update/remove require
the exact current version. Concurrent same-version changes have one winner.
There is no implicit upsert or cross-tenant fallback.

## Add and rotate credentials

Enter a credential at the hidden terminal prompt:

```sh
fgsecret add model-key
fgsecret list
fgsecret update model-key --expected-version 1
```

Press Ctrl-C to cancel without creating a record. For automation, read an
existing private input file instead of putting the value in process arguments:

```sh
fgsecret add another-key --stdin < /absolute/private/credential-input
```

Input is UTF-8, nonempty and at most 4 KiB. One final LF or CRLF is removed as a
line terminator; internal newlines are preserved. Values are parsed as data,
never sourced or executed. Secret mutation output and lists contain names,
versions and state, never values. There is no operator command to print a secret.

```sh
fgsecret remove model-key --expected-version 2
fgsecret update model-key --expected-version 3
```

Removal denies subsequent runtime reads. Restoring requires the tombstone's
current version, so it cannot reset the revision or overwrite a newer value.
Secret administration grants do not imply runtime read or signing-key authority.

## Use a named model profile

Store only a scoped reference to the credential:

```sh
fgconfig add model.review --value-json '{
  "schema_version": 1,
  "name": "review",
  "scope": {"project":"demo","environment":"local","application":"review","tenant":"firm-a"},
  "provider": "openai-compatible",
  "model": "your-model",
  "endpoint_binding": "approved-model",
  "secret_reference": {
    "scope": {"project":"demo","environment":"local","application":"review","tenant":"firm-a"},
    "name": "model-key"
  },
  "capabilities": ["chat"],
  "max_output_tokens": 256,
  "timeout_ms": 60000
}'
```

The operator binds `approved-model` to its allowed URL, provider and credential
handles in the native adapter descriptor. A profile cannot introduce an arbitrary
URL or send a credential to another registered provider. A credential-free local
Ollama profile uses provider `ollama`, its actual local model name and
`secret_reference: null`; its registered endpoint must explicitly allow anonymous
access. The example is configuration, not a claim that a particular live provider
or model has been qualified.

Select the CLI-managed backend in the existing development adapter descriptor:

```json
{
  "profile_config": {
    "project_root": "/absolute/path/local-settings-demo",
    "scope": {"project":"demo","environment":"local","application":"review","tenant":"firm-a"},
    "key": "model.review"
  },
  "local_secret_project": "/absolute/path/local-settings-demo"
}
```

These fields are part of the complete operator descriptor, not a standalone
descriptor. Keep its existing actor, service token, listen address and endpoint
registry, and grant `review` and `model-key` only where authorized. Select exactly
one of `profile`/`profile_config` and one credential backend. The running adapter
refreshes the profile and credential on each authorized call. Changes apply
without restart; removed profiles or credentials fail closed without fallback.
Worker results contain model identity/text/usage, not the credential.

## Migrate an existing token-file binding

Keep the original private token file and descriptor while verifying the new path:

```sh
fgsecret add model-key --stdin < /absolute/private/existing-model-token
```

In a copy of the descriptor, replace `credential_file` with
`local_secret_project`, keep the same authorized handle in the model profile, and
select `profile_config` if moving the inline profile into configuration. Do not
select both credential backends. Verify the scoped signed worker call, rotate
through `fgsecret update`, then verify another call observes the replacement.
For rollback, restore the original descriptor and restart its adapter. Nothing
automatically deletes or rewrites old token files, profiles, signing keys or cases.

## Storage, recovery and production boundaries

Configuration and secrets use separate private `config.env`/`secrets.env`
namespaces below `.fastgentic/local-values`. Directories are owner-only 0700,
files 0600; symlinks, hard links, foreign ownership and shared permissions are
refused. Generated ignore rules protect new directories. Existing insufficient
rules produce a warning; ignore rules cannot protect already tracked or
force-added files.

Writes lock the scope, sync a private temporary file, rename atomically and sync
the directory. A killed writer leaves the old or new complete version. An
uncommitted private temporary file may remain; normal resolution ignores it.
This is process-crash protection, not a power-loss or secure-erasure guarantee.
If a directory sync fails after rename, the result is `CommitUncertain`: inspect
the authoritative version before deciding what to do; never blindly retry.

Native caches hold at most 32 entries for one second. Each access rechecks grants,
file identity, ownership, modes and link count before using cached data. Changes
from other processes invalidate the cache; removal, unreadable files and lock
timeouts fail closed. Secret cache copies are zeroized on eviction/drop as a
best effort; caller, SDK, allocator and filesystem copies are not guaranteed erased.

These local guarantees do not imply distributed cache consistency or a production
backend. [Encrypted database/Vault operations](demos/value-secrets-operations.md)
have separate implementations and qualification. Production CLI/adapter loading,
workload delivery, key-provider routing and full restore remain in addendum 4;
the complete demo/provider-mode migration remains in addendum 5.
