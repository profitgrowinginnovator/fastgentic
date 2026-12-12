# Observe the funding read before gift upload

Hosted run 49016376810 passed Travel, Invoice, Network and Explorer, but House
Buying timed out waiting for its gift upload field. The funding UI renders that
field only after the accepted-offer read completes. The old browser check did
not observe the read outcome and had opened the lawyer's page after the buyer's.
The hosted log does not establish whether the read failed or was delayed.

The check now foregrounds the buyer, observes the first funding POST, waits for
the bounded read to settle and rejects a visible funding error before attempting
an upload. Diagnostics contain only HTTP status, elapsed time and bounded
execution status/failure codes. No request body, credentials or case data is
logged. There is still exactly one click; no uncertain effect is retried.

Actual local qualification on 2026-12-12 passed the five independent participants,
both browser-signed client instructions, real gift upload and firm claim, and
cross-firm rejection. Funding reads completed in 6,510 and 12,870 ms. The same run
also passed contract review, gateway restart with retained waiting execution,
the original 5,007-byte DOCX, independent countersignature, and real cited advice
in 10,932 ms. This records those completed stages; it does not claim a full
hosted or public qualification pass.

```sh
PATH=/private/tmp/fastgentic-ollama-0.40.21:/Users/maarten/.nvm/versions/node/v24.18.0/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin \
target/debug/fastgentic-distribution qualify-demos \
  /private/tmp/fastgentic-rust-demo-qualify-set --demo house-buying
```
