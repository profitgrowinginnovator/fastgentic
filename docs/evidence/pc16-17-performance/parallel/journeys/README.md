# Local installed journeys · 28 December 2026

The locally built 33e5f5ed CLI and current webchat ran with private test
publisher keys, synthetic clients and the bundled test data. The retained
service fixture launches the runtime directly with a cleared environment,
so these totals do not measure the CLI's six-worker startup cap. Times
include fixture preparation, the browser, audit and offline cache checks.
The columns are from macOS /usr/bin/time -l and cover one run each.

| Journey | Wall s | User CPU s | System CPU s | Max RSS bytes |
|---|---:|---:|---:|---:|
| Network | 80.82 | 201.34 | 12.21 | 379142144 |
| Travel | 82.65 | 205.97 | 12.70 | 400506880 |
| Manual | 160.74 | 224.57 | 26.31 | 343162880 |
| Assisted with human clients | 139.73 | 221.22 | 25.40 | 420921344 |
| Hands-free | 158.86 | 223.44 | 29.82 | 407764992 |

Network and Travel checked 12 restored paths each, including private
offers, cross-participant denials, transaction receipts and three and
four MCP calls respectively. Travel verified manager acceptance and
decline. The first Travel run stopped on unavailable actions for the
third participant. A fresh run passed after adding response diagnostics.
The first interactive run timed out after step 16 before buyer exchange
authority. The test now detects stopped or held simulations and gives
automated work the same five-minute window as the controller. Its
successful rerun finished in less than the previous timeout. Neither
intermittent failure has an established root cause.

All three sale modes passed the independent receipt and registration
audit for DOCX and PMD. Registration and payment are synthetic. Assisted
uses local Gemma 3. See [90 authenticated reads](sale-reads.jsonl) for
the manual and hands-free runs. Warm p95 was 94.81 ms manual and 165.79
and 194.50 ms before and after restart for hands-free. These are total
request durations. No conclusions about isolated admission or inference.

## Reproduction

Build each package using scripts/demos/webchat.mjs with fresh build and
output directories, the local installed runtime and examples/APP/demo.json.
Set FASTGENTIC_PACKAGE to the output directory, FASTGENTIC_DESCRIPTOR to
the absolute demo.json path, FASTGENTIC_RETAINED_RUNTIME to the inner CLI,
FASTGENTIC_LOCAL_BROWSER=1 and CHROMIUM_PATH to the Chromium executable.
Use FASTGENTIC_COMPLETE_SALE=1 for sales and FASTGENTIC_MEASURE_ENTRY=1
for the separate reads. For assisted, use a private prepared model object
directory and local settings through FASTGENTIC_TEST_OBJECTS and
FASTGENTIC_TEST_SETTINGS. Run each mode separately with
FASTGENTIC_TEST_INTERACTIVE=1 or 0. Use the CLI test binary built by Cargo.

```sh
cargo test --locked --offline -p fastgentic --bin fastgentic --no-run
/usr/bin/time -l "$TEST_BINARY" prepare_built_portable_package --ignored --nocapture
```

The top-level application.wasm SHA-256 values are listed below.

| App | Digest |
|---|---|
| Network | 84a7060e1b0d3ce976a1c5bd095d83ad78b5b94b5c58617ddcddb3fdd927bd46 |
| Travel | 607bd5ca259d84f952f02b5681e11e11d63cef8e9ff7558c8eccbb818b7546c6 |
| House Buying | 614924615dfda05130bc1dcf44105cc802dcee4c95673f7e327711463f008b8d |
| Assisted | e38db4e92bb36b84813c5d0a66316da012a25f42abf82c4ed3d3dd8ab1fd82eb |
