# Travel case-opening response

Hosted run 49003022717 built the website packages and passed Explorer, Network
and Invoice. Travel failed waiting for `flight-1930` without reporting whether
its preceding case-open request had completed. That locator failure does not
identify the underlying operation outcome.

The browser now observes the single opening POST response directly, with a
bounded five-minute wait for the complete sequence of signed host operations.
It records only HTTP status, elapsed time, execution/subscription/decision and
bounded effect target/state metadata; no request body, token or generated text.
It requires HTTP 200 and the expected waiting traveller decision before choosing
a flight. It never resends the opening instruction after an uncertain result.

Actual local signed Travel qualification passed with the changed browser on
2026-12-12, exit 0. Opening took 93,157 ms, returned HTTP 200, reached
`traveller_decision` and had eleven receipted effects. The journey then verified
traveller approval denial, manager approval, real pinned all-minilm retrieval,
and a durable SQLite booking. Owned native services stopped successfully. The
synthetic MCP suppliers and role selector remain explicitly simulated.

This is a local pass against the existing qualified package, not a claim that
the new hosted diagnostic has passed or that a new package was rebuilt.
