# Rust website qualification runner

`fastgentic-distribution qualify-demos PACKAGES` implements the existing publisher
journey orchestration with native Rust. `--demo ID` selects a real catalog entry;
`--cli PATH` allows an explicit qualified CLI for a single-package local check.
Browser JavaScript stays unchanged. Manual demo users do not run this maintainer
command or install browser automation tools.

The runner allocates listener bindings, writes private launch descriptors, starts
owned native worker groups with a restricted environment, checks exact readiness
ports, runs every declared browser journey and preserves private case directories.
It retains the full House Buying approved-enquiry receipt check, full browser
driver and ordinary website restart after completion. It reports fixed diagnostic
classifications rather than exporting raw private worker logs. Native SIGINT and
SIGTERM cancellation triggers bounded group cleanup on Unix; Windows uses its
native interrupt event and owned-tree termination, pending native qualification.

Actual local results on 2026-12-12:

```text
PATH=/private/tmp/fastgentic-ollama-0.40.21:$PATH cargo run --locked -p fastgentic-distribution -- qualify-demos /private/tmp/fastgentic-rust-demo-qualify-set --demo travel
real pinned all-minilm embeddings; traveller approval denied; manager approved
completed native SQLite booking; browser screenshot inspected
exit 0

PATH=/private/tmp/fastgentic-ollama-0.40.21:$PATH FASTGENTIC_QUALIFY_PACKAGES=/private/tmp/fastgentic-rust-demo-qualify-set cargo test --locked -p fastgentic-distribution --test demo_cancellation -- --ignored --nocapture
1 passed; 0 failed; 0 ignored; exit 0
```

The cancellation test launches the actual prepared Travel factory, interrupts the
Rust qualifier, requires an explicit cancelled result and verifies that its owned
process group no longer exists. It does not replace the factory with a fake.
The first test invocation used Cargo's crate working directory; the integration
test now explicitly selects the repository root and the final invocation passed.

Unit checks also passed for binding mismatch, refusing descriptor overwrite and
credential-canary redaction from startup diagnostics. Formatting and Clippy with
`-D warnings` passed. Native external-tool tests are explicitly ignored by default
and are run separately with the prerequisites above.

The first Travel package selected was older than the existing policy-receipt
repair; it correctly failed website readiness and was not counted as a pass.
The successful fresh case used `target/demo-travel-policy-receipt-package`.
The Travel journey ran before the additional cancellation checks; the real
cancellation path was then tested independently against the native factory.

House Buying's full journey subsequently passed through the Rust replacement with
fresh current-source artifacts and the 120-second review deadline. The first legal
review returned waiting with no failure in 9,765 ms. The unchanged drivers checked
five-party intake, browser signatures, gift denial, tracked DOCX review/revision,
independent countersignatures, real cited model retrieval, gateway restart,
inspector permissions, cross-firm enquiries, bilateral price/date instructions,
three human reviews, funding/reconciliation and independent payment verification.
The transaction then exchanged, completed, released keys and registered title.
It recorded two independent client decisions, two verified lawyer signatures,
two remote acknowledgements, two estate milestones and four local completion
events. The ordinary website reopened the completed case before the runner
reported success and cleaned up. Command exit: 0. See
[the full log](house-buying-rust-full.log).

CI now calls the compiled Rust qualifier in place of `scripts/demos/qualify.py`.
Other native website platform paths and public GitHub acceptance remain separate
requirements. This does not establish six-platform website support or a published
0.3.0 release.
