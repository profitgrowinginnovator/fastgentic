# A shift in operations and a journey home

The two previews below use the shared Fastgentic webchat and signed JSON workflows. Each preview opens three separate participant sessions. The browser tests use synthetic incidents, inventory, supplier responses and decisions. No traffic is moved and no tickets are bought.

## Network operations

Start in Leeds. Compare optical power with the predicted load on the backup path. Confirm capacity and select **Reroute to edge-b**. When the field report arrives, decide whether to keep the route or roll back. Try York and Hull directly from the queue, then move to the next page for Durham.

## My journey

Open **Choose a route** and compare the fare with the £250 limit. Pick the train to check the seat and coach before confirming or releasing the reservation. The flight needs an exception for £135 over the limit. That branch ends at the review handoff. Open **Travel support** to set a reminder or arrange step-free assistance.

## Browser gallery

### Network incident

| Step | Desktop | Phone |
| --- | --- | --- |
| Overview | [Light](screens/network-home-desktop-light.png) · [Dark](screens/network-home-desktop-dark.png) | [Light](screens/network-home-mobile-light.png) · [Dark](screens/network-home-mobile-dark.png) |
| Details | [Light](screens/network-detail-desktop-light.png) · [Dark](screens/network-detail-desktop-dark.png) | [Light](screens/network-detail-mobile-light.png) · [Dark](screens/network-detail-mobile-dark.png) |
| Review | [Light](screens/network-review-desktop-light.png) · [Dark](screens/network-review-desktop-dark.png) | [Light](screens/network-review-mobile-light.png) · [Dark](screens/network-review-mobile-dark.png) |

![Field report in webchat](screens/network-review-desktop-light.png)

### Travel choices

| Step | Desktop | Phone |
| --- | --- | --- |
| Overview | [Light](screens/travel-home-desktop-light.png) · [Dark](screens/travel-home-desktop-dark.png) | [Light](screens/travel-home-mobile-light.png) · [Dark](screens/travel-home-mobile-dark.png) |
| Details | [Light](screens/travel-detail-desktop-light.png) · [Dark](screens/travel-detail-desktop-dark.png) | [Light](screens/travel-detail-mobile-light.png) · [Dark](screens/travel-detail-mobile-dark.png) |
| Review | [Light](screens/travel-review-desktop-light.png) · [Dark](screens/travel-review-desktop-dark.png) | [Light](screens/travel-review-mobile-light.png) · [Dark](screens/travel-review-mobile-dark.png) |

![Seat confirmation in webchat](screens/travel-review-desktop-light.png)

These previews need a CLI with record migrations. The signed 0.5.2 preview
predates this capability. The published catalogue can still serve earlier
versions. Both examples use local synthetic inputs and need no API key.
The flight choice records that approval is needed. It does not send a
message or issue a ticket.
