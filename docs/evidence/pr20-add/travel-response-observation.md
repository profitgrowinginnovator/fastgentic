# Travel qualification response observation

Final-main run 49187310014 at eb3ccb6 reached Travel's traveller choice on
2026-12-14, then failed waiting for `manager_decision` in the browser. The case
opening itself returned HTTP 200, `waiting` / `traveller_decision`, with its
eleven recorded effect receipts, after 284,885 ms. The next instruction was
followed only by a 180-second DOM wait, so the log did not establish whether its
HTTP operation was still running or had returned an error.

The native centre permits 220 seconds for an individual host operation and
combines several host operations and signed observations in one HTTP response.
A shorter DOM wait cannot establish the result of that instruction.

The browser driver now observes exactly one POST response for case opening,
traveller selection, denied traveller approval and manager approval. Each
response has a bounded ten-minute observation budget, followed by the existing
three-minute DOM budget. Registration precedes the click; both promises have
handlers. No action is retried and no production operation deadline changes.
The log contains only HTTP status, elapsed time, execution/subscription/decision
metadata and bounded effect states, not prompts, credentials or case contents.

Selection must return HTTP 200 and the actual waiting manager subscription.
Traveller approval must return the native centre's rejection status 409.
Manager approval must return HTTP 200 and actual execution completion, including
the retained-task resume path. Existing independent native SQLite booking and
replay checks remain required. A transport timeout, uncertain effect or wrong
state fails qualification; it is not treated as completion.

`node --check scripts/demos/travel-native-browser.mjs` and diff whitespace checks
pass. The corrected complete signed Travel journey still requires its actual
qualification run. No flaky-test or successful-journey claim is inferred from
the earlier timeout. The runtime, application definitions, original 110 guest
sources and public version 0.3.1 are unchanged by this test-driver repair.
