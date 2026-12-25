# A shift in operations and a journey home

Both previews use Fastgentic webchat and signed JSON workflows. Network
opens three independent operator sessions. Travel opens four passenger
sessions and a separate manager inbox. The scenarios use synthetic
incidents, inventory and fares. No traffic moves and no real tickets are bought.

## Network operations

Start in Leeds. Compare optical power with the predicted load on the backup path. Confirm capacity and select **Reroute to edge-b**. When the field report arrives, decide whether to keep the route or roll back. Try York and Hull directly from the queue, then move to the next page for Durham.

## My journey

Open **Choose a route** and compare the fare with the £250 limit. Pick
the train to check the seat and coach before confirming or releasing the
reservation. Open **Travel support** to set a reminder or arrange assistance.

### Ask for a fare exception

1. As Alex Morgan, choose **Request flight**. The £385 flight needs
   approval for £135 above policy. Alex has no ticket yet.
2. In Jordan Blake’s tab, choose **Refresh requests**. Open Alex’s row,
   compare the flight with the £145 train and confirm **Approve £135 extra**.
3. Return to Alex’s tab and reopen the route actions. The signed flow
   finishes the simulated reservation and displays `DEMO-FG101`.
4. Request the flight as Zoe Chen. This time choose **Decline exception**
   from the row actions in Jordan’s inbox. Zoe sees the decline when she
   returns. Alex’s reservation is unchanged.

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

### Travel approvals

| Step | Desktop | Phone |
| --- | --- | --- |
| Manager queue | [Light](screens/travel-queue-desktop-light.png) · [Dark](screens/travel-queue-desktop-dark.png) | [Light](screens/travel-queue-mobile-light.png) · [Dark](screens/travel-queue-mobile-dark.png) |
| Fare decision | [Light](screens/travel-decision-desktop-light.png) · [Dark](screens/travel-decision-desktop-dark.png) | [Light](screens/travel-decision-mobile-light.png) · [Dark](screens/travel-decision-mobile-dark.png) |

![Jordan checks a £135 fare exception in Fastgentic webchat](screens/travel-decision-desktop-light.png)

These previews need a CLI with startup record migrations. Version 0.5.2
predates this capability. The published catalogue can still serve earlier
versions. Both examples use local synthetic inputs and need no API key.
The manager checks requests manually. No outside supplier or notification
service is contacted.
