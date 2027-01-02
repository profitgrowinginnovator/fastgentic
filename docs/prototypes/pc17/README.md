# Home moves · design review

Start with [the five-role sale](../../demos/webchat.md#one-property-five-people) or [the same sale with two AI analysts](firm-review/README.md). The earlier single-user design previews follow.

The two previews share the Fastgentic webchat, prices, evidence and practice outcomes.
The human-led version lets you play each part. In the digital version you
authorise a local worker, inspect the findings and make the decisions that
still belong to you. All names, documents, funds and receipts are fictional.

## Browser walkthrough

| State | Human-led | Digital worker |
| --- | --- | --- |
| Desktop desk | [Inspect the title](screens/human-inline-1440-light.png) | [Authorise a check](screens/digital-inline-1440-light.png) |
| After the first action | [Review funds](screens/human-handoff-1440-dark.png) | [Decide on exchange](screens/digital-handoff-1440-dark.png) |
| Mobile file | [Read the evidence](screens/human-purchase-390-light.png) | [See the finding](screens/digital-next-390-light.png) |
| Mobile controls | [Decide on funds](screens/human-controls-390-dark.png) | [Agree or defer](screens/digital-controls-390-dark.png) |
| Simulated receipt | [Human release](screens/human-willow-result.png) | [Digital release](screens/digital-willow-result.png) |

[Browser outcomes](browser.json) and [visual checks](visual.json) cover
the two modes. The review bundle contains the full screen set.

## Try the same move twice

Open **18 Willow Avenue** to inspect the agreed price, funding and title.
Use **Back to list** and **Actions** to continue in the row. The current
decision follows you between the two views.

| File | Human-led | Digital worker |
| --- | --- | --- |
| 18 Willow Avenue, Bath · £485,000 | Clear the title, confirm the funds, agree to exchange and release keys against the simulated receipt. | Run checks. The worker compares the references. The flow checks title and funds. Confirm exchange to simulate receipt and key release. |
| 6 Mill Lane, York · £320,000 | Request the missing declaration or refer it privately. | Check funds. The worker identifies missing proof. The flow counts only £300,000 of verified funds. Exchange stays blocked. |
| 12 Orchard Mews, Leeds · £267,500 | Compare the draft and register. Return the draft or refer the title. | Compare titles. The worker checks bays 6 and 9. The flow checks WY 78261 against WY 78216 and prevents clearance. |
| 3 Harbour View, Bristol · £560,000 | Propose 19 February, then play the buyer and accept or decline. | Check 19 February against the offer expiry. The buyer still decides. |

Try refusing consent before a check or deferring exchange. Check that the next
restricted action never appears. A conflicting or unrecognised worker answer
ends the exercise in manual review. An unavailable service can leave a
decision unconfirmed. Inspect the record before retrying.

Sign out and sign in again to practise from the start. **Complete** refers
to the current request or exercise. A hold, evidence request or referral
does not complete the purchase. No external message or money is sent.

## Review boundary

One local participant plays the roles in each isolated profile. Each session
starts from the same four files after offer acceptance. The stage indication
is session-local. The illustrated facts are signed fixture values. The worker
receives one check from the signed flow and has no tools or authority to act.
These previews do not include real firm separation, document retrieval,
legal signatures, durable reassignment, settlement or registration.

Only JSON defines the two applications. The existing catalogue renders
the table, detail, totals and controls. The shared webchat resolves issued
actions. The signed flows own transitions, holds and outcomes. The model
cannot supply UI, wording, grants or action IDs. There are no frontend,
gateway or kernel changes. See [qualification](qualification.md) for setup
and the [PC-17 brief](../../../prs/done/PC-17-house-buying.md) for the full journey.
