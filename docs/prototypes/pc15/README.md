# Review desk · Invoice and customer onboarding

[Open Fastgentic locally](http://127.0.0.1:49415) and choose the file `/private/tmp/fastgentic-pc15-webchat/target/edition/invitation` on this Mac. In the file chooser press ⇧⌘G to paste the path. The invitation is private and only works with this temporary local profile. Select **Open workspace**. Use the reference buttons above the conversation to start a practice case. **Back to case** returns to the original eight-case snapshot. Reopening a reference starts a fresh execution.

[Desktop overview](screens/overview-1440-light.png) · [Phone overview](screens/overview-390-dark.png) · [Invoice on a phone](screens/variance-390-light.png) · [Customer handoff](screens/ownership-1440-dark.png) · [Decision note](screens/ownership-actions-390-light.png)

## A morning in operations

Four synthetic invoices total £33,000. Only Northbank's £3,456 matches the order, goods receipt and supplier account. Start with Ashdown. The extra £380 plus £76 VAT explains why the reviewer asks for a £456 credit. Compare the two possible outcomes, then open the bank change. Notice that neither choice authorizes payment.

| Case | Evidence to check | Try both routes |
| --- | --- | --- |
| [INV 3048](screens/match-1440-light.png) | Northbank Print, matching delivery and unchanged bank details | Confirm checks and queue the item, or query the receipt |
| [INV 7716](screens/variance-1440-light.png) | Ashdown Logistics, 5% storage uplift against a 2% tolerance | [Request a credit](screens/variance-decision-390-light.png) or refer to the buyer |
| [INV 1029](screens/duplicate-1440-light.png) | Kestrel Office, a second PDF for a paid order | Link to the original or investigate another delivery |
| [INV 5182](screens/bank-1440-light.png) | Fenland Electrical, conflicting account endings | Record the callback evidence needed or give a reason for escalation |

For onboarding, compare consent refused with missing address evidence. Open Wren Marine next. The applicant has declared only 70% of ownership. Expand **Request evidence**, enter the missing evidence in the note and check the returned decision. Try the alternative escalation on a fresh run.

| Case | Evidence to check | Try both routes |
| --- | --- | --- |
| [C 4831](screens/consent-1440-light.png) | Noor Hamid, customer's response to notice 3.2 | Record permission or refusal |
| [C 4822](screens/address-1440-light.png) | Maya Bennett, previous address on an expired statement | Request recent proof or arrange support |
| [C 4819](screens/ownership-390-dark.png) | Wren Marine, partial declaration | [Request the register](screens/ownership-decision-390-light.png) or record a referral reason |
| [C 4806](screens/finish-1440-light.png) | Elliot Shaw, corrected name and verified address | Confirm handover or reopen checks |

## What runs

Prototype only, built from `3de24f8dbd289a8d0ee634ec8e117dc4574de3005082337d7273bf13e51da09b`. [Workspace bindings](workspace.json), a [signed synthetic index](review.json), [invoice flows](invoice.json) and [onboarding flows](onboarding.json) use Fastgentic's webchat, versioned presentation catalogue, local SDK gateway and signed WASI P3 execution. The shared workspace opens a single review session and offers eight tasks. The signed flows check the synthetic case key, use exact integer pence for invoice addition, wait for the current actor, accept a referenced decision and resume to an outcome. Two cases require bounded notes. The gateway and execution store persist execution history. No custom application code, styles, SQL, transport, test route interception or generated HTML was added.

The index and evidence are fixed synthetic snapshots. Exception labels, tolerance descriptions and progress counts are authored fixtures. The choices exercise branching and human waits. They do not validate the evidence against external records, contact anyone, move money, run identity checks or create real accounts. A visual confirmation is a usability aid. This single operator cannot demonstrate independent approval or customer authentication. The overview composer refreshes the signed record. It has no free-text assistant.

## Capability decisions before product migration

1. **Make the standard local distribution support webchat history.** The packaged store allowed invoke, resume and presentation but returned 422 for both `/conversation` and `/execution-transitions`. The existing Fastgentic SQLite provider with `execution-history` enabled fixed both. Qualify this configuration in the common installation, including size, cold startup, backward compatibility and recovery. No new domain capability is required here.
2. **Give generic records and webchat a shared paging contract.** The workspace sends `after` and reads `rows, next`. Generic record plans require `offset` and return `rows, more`. Resolve the pagination semantics centrally, including authorization and concurrent changes. Prove both an invoice queue and an applicant queue can open a selected record without custom queries. Replace the current single-screen snapshot with live rows and revision-aware updates.
3. **Resume signed reads consistently.** The first five-step entry returned HTTP 200, status `runnable`. Webchat displayed a matter-load error. Tasks already advance up to eight steps. Entry, list and detail need bounded continuation and explicit waiting/error states. This prototype uses one-step signed reads. The shell also uses fixed “matters” wording, and the input remains visible for a refresh-only route. Make labels and composer availability declarative.
4. **Connect evidence, assignment and durable work.** Qualify existing shared upload, access, task inbox and reviewer capabilities together. A reviewer must see the current revision, evidence and reason, resume the same pending task after reconnect, and reject expired, unauthorized or duplicate submissions. Include applicant consent provenance, independent invoice approval, revised evidence and escalation. Check existing support before adding platform code.
5. **Keep the migration gates.** Real order matching, duplicate detection, configurable Rig advice and retrieval, event-driven onboarding, peer review, attachments, expiry and durable record writes need separate proof. Test the same frontend against both applications after a JSON-only change. Preserve old signed releases, data and recovery paths until parity and rollback pass.

## Browser evidence and remaining scope

[16 completed choices](browser.txt), [48 checks](accessibility.json), [screens](screens) and [checksums](checksums.sha256). Chromium headless build 1255 via Playwright, axe-core 4.11.0, WCAG 2 A/AA and 2.1 AA tags. The overview, variance, consent and ownership states cover 1440×900, 1024×768, 390×844 and 320×760 in light and dark. Other cases have individual captures. No axe violations or document-width overflow in the 48 checks. Consecutive screenshots matched within each state. These are proposed baselines. Cross-revision regression, an empty live queue, full assistive technology review and owner approval remain open.

Also tested [loading](screens/loading.png), [offline task opening](screens/offline.png), keyboard retry after reconnect, required and whitespace-only note rejection, completion, and [sign-out](screens/sign-in.png). Browser checks used a local synthetic invitation. No secrets are in this folder.

[Inventory delta](inventory.json) compares all 300 rows in the PC-07 ledger to the prototype base. All 167 standalone example SQL files are accounted for by path. One schema, two statements and 21 of 133 potential embedded callers changed. A targeted text scan found another 59 possible references in examples, scripts, distribution and CLI sources. These require caller tracing and classification. They are not 59 confirmed migrations. Still review toy, parallel, hello, federation, models, infrastructure, scenarios, SDK samples and travel and house-sale migration. No existing example was changed or retired.

## Local runtime

The local server is temporary. If the process stops while the private working directories still exist, restart only the same review instance with these commands and select the same invitation. Use a fresh token file name if the process previously exited abnormally.

```sh
cd /private/tmp/fastgentic-pc15-webchat
target/history-install/bin/fastgentic sdk serve target/edition --port 49415 \
  --token-file "target/operator-$$" --web-assets target/web \
  --principal-digests target/edition/principals.json
```

[Build and validation notes](qualification.md) record the local inputs and digests. The operator profile, state and signing keys stay outside these files. After temporary files expire, the JSON and review evidence remain available.
