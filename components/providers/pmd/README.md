# PMD rendition provider

This standalone Rust guest uses the Fastgentic application ABI and WASI
Preview 3. The dependency lock pins the upstream Portable Markdown
implementation and its fonts and layout dependencies. Build it with the
repository's pinned guest tools.

```sh
python3 scripts/cargo-v4.py build --locked --release --target wasm32-wasip3 \
  --manifest-path components/providers/pmd/Cargo.toml
```

The internal `fastgentic.pmd-render@1` route takes the SHA-256 and exact
byte count of an already authorised PMD submission. Bind a private
read-only `/input` at `fs:pmd-input` and private writable `/output` at
`fs:pmd-output`. The caller needs both scopes. Give the provider only
the staging directories for its deployment trust boundary.

The provider returns a manifest of verified PMD, PDF, HTML and SVG page
digests. Rendered files use their digest as the filename. The caller
must verify the files and use the signed application's publication
workflow before any of the renditions are visible to users. Keep the
output separate from downloadable objects. A failure can leave staged
files. Reconcile those files before reclaiming storage. Exact repeat
renders accept existing objects only when their bytes match.

On a host with route-scoped fuel support, set
`"infrastructure_fuel": {"pmd-render": 200000000}` in the trusted
deployment. The provider retains the enclosing execution deadline. Record
fuel and latency against the supported document limits before promoting a
deployment profile. Bound and reconcile durable staging storage before
exposing a publication action.

For recovery, invoke the private route with the same tenant, actor, digest
and byte count, plus `"recover": true`. Successful rendering records a
private manifest after all four renditions are installed. Recovery only
reads that manifest and checks every named file for the recorded length
and SHA-256. A missing receipt or mismatched file fails closed and does
not trigger rendering. Keep the staging directory paired with the pinned
renderer release when reconciling a previous run.

A recovered manifest is evidence for operator reconciliation. The
execution store still requires the original effect ID, input digest and
scoped operator attestation before it will accept an unknown-effect
receipt. Keep publication grants and reconciliation authority separate
from renderer file access.
