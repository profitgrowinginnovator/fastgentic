# PC-15 · Review desk

The [demo launcher](#local-runtime) opens a signed-in webchat for each verified local participant. If the tab opens at sign-in, paste the **Invite code** from your private terminal and select **Open workspace**. Keep codes out of screenshots and logs.

For a shared queue, use the [team review exercise](team.md). The practice desk below keeps separate case histories for each participant.

Select any invoice or application row to open the evidence. **Actions** shows the available decisions in context. Each table starts with two rows per page. Select **2** in the pager to reach the remaining rows or choose **4** under **Rows per page**. **Back to list** returns to the same page and retains the current stage. Follow Northbank through payment scheduling and Noor through identity and address checks. Sign back in with the same invitation to continue. A different participant has separate practice cases.

[Desktop](screens/desk-1440-light.png) · [Invoice actions](screens/variance-inline-1440-light.png) · [Onboarding on a phone](screens/ownership-inline-390-dark.png) · [Local access](screens/local-390-light.png) · [Organisation sign-in](screens/sso-390-dark.png)

## A morning in operations

Four synthetic invoices total £33,000. Only Northbank's £3,456 matches the order, goods receipt and supplier account. Start with Ashdown. The extra £380 plus £76 VAT explains why the reviewer asks for a £456 credit. Compare the two possible outcomes, then open the bank change. Notice that neither choice authorizes payment.

| Case | Evidence to check | Try both routes |
| --- | --- | --- |
| [INV 3048](screens/match-detail.png) | Northbank Print, matching delivery and unchanged bank details | [Schedule or hold the payment](screens/match-follow.png) after approval, or query the receipt |
| [INV 7716](screens/variance-detail.png) | Ashdown Logistics, 5% storage uplift against a 2% tolerance | [Request a credit](screens/variance-inline-390-light.png) or refer to the buyer |
| [INV 1029](screens/duplicate-detail.png) | Kestrel Office, a second PDF for a paid order | Link to the original or investigate another delivery |
| [INV 5182](screens/bank-detail.png) | Fenland Electrical, conflicting account endings | Record the callback evidence needed or give a reason for escalation |

For onboarding, compare consent refused with missing address evidence. Open Wren Marine next. The applicant has declared only 70% of ownership. Expand **Request evidence**, enter the missing evidence in the note and check the returned decision. Try the alternative escalation on a fresh run.

| Case | Evidence to check | Try both routes |
| --- | --- | --- |
| [C 4831](screens/consent-detail.png) | Noor Hamid, customer's response to notice 3.2 | [Check identity](screens/consent-follow.png) and [confirm the address](screens/address-check.png) after consent, or record refusal |
| [C 4822](screens/address-detail.png) | Maya Bennett, previous address on an expired statement | Request recent proof or arrange support |
| [C 4819](screens/ownership-detail.png) | Wren Marine, partial declaration | [Request the register](screens/ownership-inline-390-light.png) or record a referral reason |
| [C 4806](screens/finish-detail.png) | Elliot Shaw, corrected name and verified address | Confirm handover or reopen checks |

## What runs

This design uses [workspace bindings](workspace.json), a [signed synthetic index](review.json), [invoice flows](invoice.json) and [onboarding flows](onboarding.json). The shared Fastgentic webchat renders catalogue components. The local SDK gateway runs signed WASI P3 components. No application-specific web client or server is involved. The shared webchat changes require a new SDK build.

The decision flows check the synthetic case key, calculate invoice sums in integer pence, wait for the current actor, accept a referenced decision and resume to an outcome. Two cases require a note. Opening the row after an inline decision continues the same execution. The server issues the next available actions until the case reaches an outcome. The Stage column is restored on sign-in when the deployment enables [durable assignments](durable.md). No money moves, no messages are sent and no live verification or inference takes place.

## Shared platform work

- The generic table links a unique signed row to a task offer. Inline tasks use matching signed labels and detail card titles. These static offers are bounded to 12 per workspace. Production queues still need a signed binding to a live record revision and a task reference.
- The pager handles rows in a signed snapshot. Server paging still needs a common contract for the workspace's `after` and `next` fields and the record plans' `offset` and `more` fields.
- The shipped SQLite build returned 422 for conversation and transition reads. This review uses an isolated build of the existing execution-history feature. A stock installation still needs qualification. Multi-step entry reads also need consistent continuation handling.
- Organisational login uses the existing Fastgentic OIDC client. The provider chooses authentication methods. Both local issuer runs tested cancellation, authenticated requests, denial with no invitation fallback and logout. Successful access through a configured federated business deployment, passkeys and email codes remain unverified.
- Before migration, verify real data, evidence revision, consent provenance, assignments, duplicate and stale decisions, authorization, cross-tenant isolation, recovery and rollback. Keep all old examples and signed data until parity is demonstrated.

## Review evidence

The [durable workspace](durable.md#final-recordtable-check) includes the latest [desktop](history/history-restored-1440-light.png) and [mobile](history/history-restored-390-dark.png) captures and the [current test log](history/reviewed-ui.txt). The original suite below is preserved for comparison.

[Decision checks](browser.txt) · [Accessibility and visual stability](accessibility.json) · [Local sign-in](auth-a11y.json) · [Screenshots](screens) · [Build and verification notes](qualification.md) · [Checksums](checksums.sha256)

The browser checks cover all 16 initial choices, eight follow-up decisions, continuity after an inline decision or interrupted read, keyboard use, required notes, [loading](screens/loading.png), [offline recovery](screens/offline.png) and sign-out. The desktop and phone captures include light and dark themes. Pixel comparisons of consecutive captures measure stability. Final visual acceptance, a cross-release baseline, assistive technology review and a live empty queue remain open.

[Inventory delta](inventory.json) compares all 300 rows in the PC-07 ledger to the prototype base. All 167 standalone example SQL files are accounted for by path. One schema, two statements and 21 of 133 potential embedded callers changed. A targeted text scan found another 59 possible references in examples, scripts, distribution and CLI sources. These require caller tracing and classification. They are not 59 confirmed migrations. Still review toy, parallel, hello, federation, models, infrastructure, scenarios, SDK samples and travel and house-sale migration. No existing example was changed or retired.

## Local runtime

Prepare the [durable test profile](durable.md) first. Start one copy from the repository root with a private profile, the current webchat assets and the current CLI. Keep the terminal open and use the URL it prints. Stop with Ctrl+C before restarting.

```sh
target/release/fastgentic demo run target/durable --local-webchat target/web-durable
```

[Build and validation notes](qualification.md) record the local inputs and digests. The operator profile, state and signing keys stay outside these files. After temporary files expire, the JSON and review evidence remain available.
