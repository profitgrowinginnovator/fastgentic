# Qualified model metadata

These are exact OCI manifest/configuration snapshots, not model weights or a new model. Their hashes match the existing PR-20 inference evidence. The registry no longer serves the qualified Gemma manifest at `gemma3:latest`, and manifest-by-digest lookup returns 404. Its original immutable model blobs remain available.

For a [prepared assisted sale](../house-buying-assisted/README.md), generate settings from its authenticated WASM and follow [inference setup](../../docs/operations/self-describing-demos.md#configure-inference). The local evaluation procedure below requires explicit Ollama selection. CI uses its configured model and scoped credentials.

Public packages authenticate these small snapshots. Preparation verifies their exact hashes, then obtains every weight/template/licence/parameter layer by digest from the manufacturer's registry. It never substitutes the registry's newer `latest` model. The complete Gemma content is 3,338,802,660 bytes; all-minilm is 45,961,703 bytes. Native shared caching can reuse the small metadata objects and common layers. Model licences and download consent still apply.

Keep these files byte-for-byte; `.gitattributes` disables text conversion. A model update requires new explicit pins and real inference qualification, not editing a hash to make a failed test pass.

## Signed Rig evaluation

[Advice cases](advice.json) exercise invoice and onboarding risk flags with
the same signed WASI model provider. Only the question and evidence go to
the model. Expected answers stay in the test client. A flag cannot authorize
payment, enroll a customer or replace the independent reviewer.

Use the [PC-08 Rig setup](../../docs/evidence/PR-PC-08.md) for
`FASTGENTIC_TEST_CLI`, `FASTGENTIC_MODEL_GUESTS` and
`FASTGENTIC_RIG_ADAPTER`. For a local run with an existing Ollama service
and Qwen2.5 7B (`qwen2.5:7b`), use

```sh
FASTGENTIC_LOCAL_OLLAMA=1 cargo test --locked -j2 -p fastgentic-provider-contracts \
  --test signed_model signed_tools::advice::signed_advice -- --ignored --nocapture
```

For a configured test environment omit the local flag. Supply
`FASTGENTIC_RIG_URL` (credential-free HTTPS OpenAI-compatible base URL),
`FASTGENTIC_RIG_MODEL` and `FASTGENTIC_RIG_SECRET_PROJECT` (absolute path
to a private Fastgentic qualification project). Provision the `api_key`
handle through Fastgentic secrets in the test scope below. Pass the project
path to the test, never the key. The Fastgentic config CLI creates
`model.review` in a fresh directory under the same scope. The native Rig
adapter resolves the scoped profile and credential separately.

| Project | Environment | Application | Tenant |
| --- | --- | --- | --- |
| project | local | tool-workflow | acme |

This scope belongs to the isolated test harness. It uses development
storage even when the model endpoint is remote. Never mount production
secrets. GitHub qualification requires manual dispatch from trusted main.
PR jobs must not receive credentials. The real inference check is opt-in
and does not install models or fall back to Ollama on CI.
