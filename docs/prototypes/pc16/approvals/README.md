# Travel approvals design review

Jordan Blake has three synthetic requests. Open Alex Morgan to compare
the £385 flight with the £145 train. The difference above the £250 limit
is £135. Review the reason before approving the extra cost or declining
the exception. Approval and ticket issuance are separate decisions.

| Screen | Desktop | Phone |
| --- | --- | --- |
| Queue | [Light](queue-desktop-light.png) · [Dark](queue-desktop-dark.png) | [Light](queue-mobile-light.png) · [Dark](queue-mobile-dark.png) |
| Decision | [Light](review-desktop-light.png) · [Dark](review-desktop-dark.png) | [Light](review-mobile-light.png) · [Dark](review-mobile-dark.png) |

![Travel approvals queue](queue-desktop-light.png)

The shared Fastgentic webchat rendered the signed [queue](review.json)
and [decision flows](travel.json) using the [workspace](workspace.json).
Axe found no WCAG 2.0/2.1 A or AA violations in these eight captures.
This separate design fixture has a fixed set of requests and totals.
It cannot approve passenger records. Production integration needs a
separate manager identity, a verified task receipt, revision checks,
revocation and expiry, and a durable return to the requesting traveller.
