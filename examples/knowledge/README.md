# Find the exact source of an answer

The [collection](application.json) accepts a PDF page, a UTF-8 text range or a string selected by JSON Pointer. The [sample corpus](corpus.json) contains four labelled requests. Its second warranty entry replaces the first. The text example deliberately contains an instruction. Retrieved words are data and never change the caller’s permissions.

For [prepared deployments](../../docs/operations/self-describing-demos.md), select the embedding provider through its declared settings. Keep indexes and authenticated originals in external storage. The source exercise here has no separate published descriptor.

This example uses the matching source build. The signed application describes the formats, access label, extract size and search rules. A separate provider binding fixes the tenant, application, environment, actor and embedding identity. Use a private store for each collection. Keep the immutable originals in your source system.

## What a citation means

- The ID identifies a single indexed extract. Use a separate ID for each chunk.
- The version increases when you replace or delete the extract. Supply the current version as `expected`, starting at zero. Reingesting identical bytes at the current version leaves it unchanged.
- The SHA-256 identifies the entire original document. For PDFs, `page` starts at one. For JSON, `pointer` selects one string. The byte range starts at `start` and stops before `end` in the extracted UTF-8 text.
- Search requires at least one matching term before ranking with embeddings. A miss returns `no-evidence`. Before using a result, read its ID and version again under the current principal and compare the complete citation.

The [staff handbook](handbook.json) shows how to grant a reader access to a different set of documents. It limits search to one result, requires `document:staff` and omits `index:write`. Use its own matching registry permissions. A caller who can write elsewhere still cannot delete through this reader.

The source limit is 9,216 bytes and each extract is at most 768 bytes. The local store holds up to 64 IDs including deletion markers. PDFs require a text layer. OCR, automatic whole-library ingestion and external vector services are outside this example.

## Build and verify

With the source CLI, P3 SDK and router registry set up as in the [worker guide](../workers/README.md), run these commands from the repository root.

```sh
root="$PWD"
CARGO_TARGET_DIR="$root/target" python3 scripts/cargo-v4.py build --locked --release --target wasm32-wasip3 -p fastgentic-ai-capabilities --bin knowledge-runtime -p fastgentic-policy-index-provider --bins
fastgentic init library
cd library
mkdir registry
cp "$ROUTER_REGISTRY/router.json" "$ROUTER_REGISTRY/capability-router.wasm" registry/
cp "$root/examples/knowledge/knowledge.extension.json" registry/
wasm-tools strip "$root/target/wasm32-wasip3/release/knowledge-runtime.wasm" -o registry/knowledge-runtime.wasm
cp "$root/examples/knowledge/application.json" .
export FASTGENTIC_REGISTRY="$PWD/registry"
```

For execution, bind your own tenant and adapter before signing. Set `signing.tenant` to the trusted deployment tenant. Add the adapter's exact `tcp:connect:HOST:PORT` grant to the application permissions and the registry permissions. Only grant the address approved for your model binding. The CLI tests allocate a loopback port for each run, so the resulting release digests vary.

Review the [registry descriptor](knowledge.extension.json). Set `public` in the generated `fastgentic.json` to `{"local.knowledge":"knowledge"}` and set `scopes` to the reviewed permissions from `capabilities.knowledge.permissions`.

```sh
fastgentic validate application.json
fastgentic build application.json -o application.wasm
fastgentic export application.wasm -o recovered.json
fastgentic validate recovered.json
fastgentic build recovered.json -o rebuilt.wasm
cmp application.wasm rebuilt.wasm
```

The build contains no documents or credentials. Execution also needs the index, store, model and execution journal bindings. The [signed integration test](../../crates/provider-contracts/tests/support/signed_rag.rs) shows the private test setup and provider grants. Its embedding server returns fixture vectors. Its results measure retrieval and citation handling on these examples only.

## Read an immutable snapshot

If a system of record already identifies the authorized version, a private read-only snapshot can supply the exact extract without an embedding call. This uses the same policy index provider and source parsers. The signed application supplies the original file hash as the lookup ID and a positive integer version. Use a new private directory per tenant and collection.

Place a `config.json` like this in that directory. Replace all sample values with the deployment's authenticated identities and access label.

```json
{"schema_version":1,"tenant":"example","actors":["reviewer"],"access":"evidence"}
```

Name each entry `SHA256-VERSION.json` using the lowercase hexadecimal hash of the original bytes. The following example stores the full UTF-8 text “Hello”.

```json
{"version":1,"source":{"mime":"text/plain","content_base64":"SGVsbG8="}}
```

Use the verified source bytes, MIME type and optional page, JSON pointer or byte range from the ordinary ingestion contract. Mount this directory read-only at `/binding`. Grant the store `fs:policy-index`, `index:read` and `document:evidence`. A read checks the tenant, actor, label, version and digest. No request may select an arbitrary file path. This profile rejects writes and similarity searches. Keep per-record authorization in the calling application and recheck it before disclosure.
