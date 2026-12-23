# PC-16 design review

These two synthetic exercises use the same Fastgentic webchat, JSON-render catalogue and signed flow engine. Each folder contains the overview in `review.json`, the choices and signed cards in the domain JSON, and the workspace bindings in `workspace.json`. Each row label must exactly match a visible cell and the signed detail title. A mismatch disables its actions.

## Network operations

![Network queue](screens/network-home-desktop-light.png)

Open **Leeds** to check the affected path, measured optical power and forecast backup utilisation. Confirm the capacity check, then **Reroute to edge-b**. Check the simulated field report before verifying recovery or rolling back. Use **Actions** on York or Hull to work directly from the queue. Durham is on page two.

[Phone](screens/network-home-mobile-light.png) · [Dark mode](screens/network-home-desktop-dark.png) · [Incident](screens/network-detail-desktop-light.png) · [Field report](screens/network-review.png)

## My journey

![Journey choices](screens/travel-home-desktop-light.png)

Open **Choose a route** after the cancellation. The train is within the £250 limit. Check coach, seat and fare before confirming it or releasing the seat. Alternatively request the flight, which costs £135 above the limit. The request ends at the review handoff. Try setting a reminder or arranging a step-free meeting point from **Travel support**.

[Phone](screens/travel-home-mobile-light.png) · [Dark mode](screens/travel-home-desktop-dark.png) · [Alternatives](screens/travel-detail-desktop-light.png) · [Seat check](screens/travel-review.png)

## Boundary

The waits, decisions and saved results run locally. All measurements, times, policy outcomes, supplier responses and reports are illustrative fixtures. No live alerts, AI calls, device operations, bookings, messages, payments or manager deliveries occur. Each account has its own practice history. The overview metrics describe the initial scenario. Check the row for the latest decision.

The signed catalogue can show path evidence and a capacity chart. Interactive topology and directly selectable fare cards would need shared catalogue support. The overview's “Complete” caption refers to loading the overview, which can be confusing while individual tasks are still pending.

Design review precedes implementation. Event ingestion, policy evaluation, grounded recommendations, real role handoffs, idempotent simulated providers and migration of the legacy profiles and 21 SQL files remain outside this prototype. No legacy apps or delivery jobs changed.

## Local checks on 23 December 2026

Base revision `b29c9c41a9c7b9f771e532f155f9710bcd3896d4d4bec29b476224c989241d4a`. The local Fastgentic 0.5.2 release CLI came from `d27e28f01`, which changes only the preview trigger relative to that base. Components were built with local development signing keys and the history-enabled development engine. They have no distribution signatures.

The profile follows the [durable workspace procedure](../pc15/durable.md). For each domain, use a separate private profile, build the review and domain definitions with `fastgentic build`, and combine just those two route manifests. Derive subscription grants from the domain actions. Bind each task to its own route and the immutable `case_id`. Build the webchat with Node 24.18.0 and `sdk/embed/build-workspace.mjs` using that domain’s workspace file. Keep the execution store, keys, invitations and identities private. The owner sessions used the CLI’s private local-webchat mode with clean stores. These profiles are local previews and are unavailable from the public demo catalogue.

- Browser checks used Chrome 159.0.8154.113 and the Fastgentic SDK server. Three distinct test identities exercised all three exits from each of seven tasks, including the second page of incidents. All 21 outcomes appeared. The two primary cases resumed their second step after sign-out and final results survived the next login for all three accounts.
- Reviewed 1440 × 960 and 390 × 844 screens in both themes. Axe 4.11.0 found no WCAG 2.0 or 2.1 A/AA violations in those 16 overview and detail states. A second capture matched all 16 PNG files byte for byte. Also checked horizontal page overflow at 320 px. These are local baselines. Loading, offline recovery, stale events, full keyboard and assistive technology coverage still need qualification.
- Debug hosts returned HTTP 429 during cold load. A first draft used mismatched labels and webchat correctly refused the actions. Aligned labels in JSON, rebuilt, started fresh stores, and reran the checks. The optimized CLI built in 10 min 16 s and started each private preview before opening its browser tab.
- [Checksums](artifacts.sha256) cover the JSON, built WASM and shared client bundle. The two JavaScript files have identical bytes. The profiles use different data and workspace bindings.
