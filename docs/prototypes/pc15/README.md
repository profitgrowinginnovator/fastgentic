# PC-15 · Review desk

[Open Fastgentic locally](http://127.0.0.1:49415) on this Mac. Select **Choose invitation file**, press ⇧⌘G and paste `/private/tmp/fastgentic-pc15-webchat/target/desk/invitation`. Choose **Open workspace**. The file is private and works with this temporary local profile. Keep it outside the review package.

Select any invoice or application row to open the evidence. **Actions** shows the available decisions in context. Each table starts with two rows per page. Select **2** in the pager to reach the remaining rows or choose **4** under **Rows per page**. **Back to list** returns to the same page.

[Desktop](screens/desk-1440-light.png) · [Invoice actions](screens/variance-inline-1440-light.png) · [Onboarding on a phone](screens/ownership-inline-390-dark.png) · [Local access](screens/local-390-light.png) · [Organisation sign-in](screens/sso-390-dark.png)

## A morning in operations

Four synthetic invoices total £33,000. Only Northbank's £3,456 matches the order, goods receipt and supplier account. Start with Ashdown. The extra £380 plus £76 VAT explains why the reviewer asks for a £456 credit. Compare the two possible outcomes, then open the bank change. Notice that neither choice authorizes payment.

| Case | Evidence to check | Try both routes |
| --- | --- | --- |
| [INV 3048](screens/match-detail.png) | Northbank Print, matching delivery and unchanged bank details | Confirm checks and queue the item, or query the receipt |
| [INV 7716](screens/variance-detail.png) | Ashdown Logistics, 5% storage uplift against a 2% tolerance | [Request a credit](screens/variance-inline-390-light.png) or refer to the buyer |
| [INV 1029](screens/duplicate-detail.png) | Kestrel Office, a second PDF for a paid order | Link to the original or investigate another delivery |
| [INV 5182](screens/bank-detail.png) | Fenland Electrical, conflicting account endings | Record the callback evidence needed or give a reason for escalation |

For onboarding, compare consent refused with missing address evidence. Open Wren Marine next. The applicant has declared only 70% of ownership. Expand **Request evidence**, enter the missing evidence in the note and check the returned decision. Try the alternative escalation on a fresh run.

| Case | Evidence to check | Try both routes |
| --- | --- | --- |
| [C 4831](screens/consent-detail.png) | Noor Hamid, customer's response to notice 3.2 | Record permission or refusal |
| [C 4822](screens/address-detail.png) | Maya Bennett, previous address on an expired statement | Request recent proof or arrange support |
| [C 4819](screens/ownership-detail.png) | Wren Marine, partial declaration | [Request the register](screens/ownership-inline-390-light.png) or record a referral reason |
| [C 4806](screens/finish-detail.png) | Elliot Shaw, corrected name and verified address | Confirm handover or reopen checks |

## What runs

This design uses [workspace bindings](workspace.json), a [signed synthetic index](review.json), [invoice flows](invoice.json) and [onboarding flows](onboarding.json). The shared Fastgentic webchat renders catalogue components. The local SDK gateway runs signed WASI P3 components. No application-specific web client or server is involved. The shared webchat changes require a new SDK build.

The decision flows check the synthetic case key, calculate invoice sums in integer pence, wait for the current actor, accept a referenced decision and resume to an outcome. Two cases require a note. Opening the row after an inline decision shows the same execution. Returning to the list and starting that case again creates a fresh practice run. The desk totals, checks and exception labels are a fixed snapshot. No money moves, no messages are sent and no live verification or inference takes place.

## Shared platform work

- The generic table links a unique signed row to a task offer. Inline tasks use matching signed labels and detail card titles. These static offers are bounded to 12 per workspace. Production queues still need a signed binding to a live record revision and a task reference.
- The pager handles rows in a signed snapshot. Server paging still needs a common contract for the workspace's `after` and `next` fields and the record plans' `offset` and `more` fields.
- The shipped SQLite build returned 422 for conversation and transition reads. This review uses an isolated build of the existing execution-history feature. A stock installation still needs qualification. Multi-step entry reads also need consistent continuation handling.
- Organisational login uses the existing Fastgentic OIDC client. The provider chooses authentication methods. Both local issuer runs tested cancellation, authenticated requests, denial with no invitation fallback and logout. Successful access through a configured federated business deployment, passkeys and email codes remain unverified.
- Before migration, verify real data, evidence revision, consent provenance, assignments, duplicate and stale decisions, authorization, cross-tenant isolation, recovery and rollback. Keep all old examples and signed data until parity is demonstrated.

## Review evidence

[Decision checks](browser.txt) · [Accessibility and visual stability](accessibility.json) · [Local sign-in](auth-a11y.json) · [Screenshots](screens) · [Build and verification notes](qualification.md) · [Checksums](checksums.sha256)

The browser checks cover all 16 decisions, matching execution after an inline decision, keyboard use, required notes, [loading](screens/loading.png), [offline recovery](screens/offline.png) and sign-out. The desktop and phone captures include light and dark themes. Pixel comparisons of consecutive captures measure stability. Final visual acceptance, a cross-release baseline, assistive technology review and a live empty queue remain open.

[Inventory delta](inventory.json) compares all 300 rows in the PC-07 ledger to the prototype base. All 167 standalone example SQL files are accounted for by path. One schema, two statements and 21 of 133 potential embedded callers changed. A targeted text scan found another 59 possible references in examples, scripts, distribution and CLI sources. These require caller tracing and classification. They are not 59 confirmed migrations. Still review toy, parallel, hello, federation, models, infrastructure, scenarios, SDK samples and travel and house-sale migration. No existing example was changed or retired.

## Local runtime

The local server is temporary. If the process stops while the private working directories still exist, restart only the same review instance with these commands and select the same invitation. Use a fresh token file name if the process previously exited abnormally.

```sh
cd /private/tmp/fastgentic-pc15-webchat
target/history-install/bin/fastgentic sdk serve target/desk --port 49415 \
  --token-file "target/operator-$$" --web-assets target/row-web \
  --principal-digests target/desk/principals.json
```

[Build and validation notes](qualification.md) record the local inputs and digests. The operator profile, state and signing keys stay outside these files. After temporary files expire, the JSON and review evidence remain available.
