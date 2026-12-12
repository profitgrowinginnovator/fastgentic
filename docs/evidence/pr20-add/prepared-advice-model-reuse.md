# Prepared advice uses the owned model service

Hosted run 49003022717 passed House Buying's review/DOCX/restart/peer, enquiry,
negotiation, date and funding checks, then failed waiting for the late cited
advice draft. Its helper started and warmed Ollama on fixed source port 49328,
while the native prepared case's signed bindings used the allocated `p49273`
endpoint. That created a second model process and warmed the wrong service.

The helper now resolves the existing prepared endpoint mapping. In prepared mode
it cannot launch another model process. It checks both active model manifest
digests against the verified cache, then warms the actual owned Gemma service.
Standalone source development keeps its existing owned-process path. No manual
demo environment variables or new end-user prerequisites are introduced.

The browser observes the single advice POST response before looking for its UI
result, logs only status/timing/role and a bounded failure code, and requires a
completed execution. It never retries an uncertain model effect. The existing
180-second request observation bound and actual model deadline are retained.

Actual focused regression on 2026-12-12, exit 0:

```sh
FASTGENTIC_HOUSE_PACKAGE=target/house-buying-rust-qualifier-package \
FASTGENTIC_TEST_OLLAMA=/private/tmp/fastgentic-ollama-0.40.21/ollama \
cargo test --locked -p fastgentic-distribution \
  prepared_advice_reuses_the_actual_rust_owned_model_service -- --ignored --nocapture
```

The ignored prerequisite-dependent Rust test creates a fresh actual native
factory case and owns exactly its factory and model services. Browser tooling
cannot launch a model. It uses the real packaged shared frontend, fresh signatures,
private role credentials, real Gemma/embeddings and independent SQLite assertions.
Both HTTP requests completed: buyer 11,871 ms, firm 7,589 ms. The real responses
reported 73/49 generated tokens and the correct permitted mortgage/gift citations;
foreign citation access remained denied. Owned services were cleaned up. The
whole focused test took 48.43 seconds.

The first focused test setup lacked the optional standalone web directory and
stopped before a case request; the corrected setup copies the packaged shared
frontend rather than rebuilding it. This focused pass does not establish a new
full House Buying or public GitHub pass. The complete hosted journey remains
required, and no qualification receipt was created by this partial test.

Run 49005930462 exposed the same missing readiness observation in the earlier
deep browser's advice step after a long DOCX review. That driver now warms and
verifies its existing model through the private launch descriptor immediately
before advice, and checks the one HTTP result explicitly. It still exercises
the original cold contract review first; its 120-second model policy is unchanged.

The actual focused regression now exercises both endpoint forms: the prepared
mapping and the explicit descriptor address, with no model launch permitted in
either mode. The real two-role journey passed twice against one fresh signed
case and one owned model process: four completed model requests, correct citations,
reported tokens and SQLite/role checks. The descriptor-mode responses completed
in 10,932/7,548 ms; the combined regression passed in 83.94 seconds. This also
remains a focused result, not a full hosted House Buying pass.
