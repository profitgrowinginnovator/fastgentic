# Shared inbox visual reference

On 24 December 2026 the owner approved the current shared stylesheet across the 40 views in [screens](screens/). The [PC-09 captures](../pc09/screens/) remain historical evidence. This approval covers the existing appearance only.

The [browser test](../../../sdk/tests/work-browser.mjs) uses the shared React SDK and an authenticated fixture connected to the provider transaction. It checks the four widths 1440, 1024, 390 and 320 in both themes. It requires two consecutive byte-identical captures and allows up to 12 attempts to settle after a resize. A capture fails above 40 changed pixels or on any size mismatch. It also checks overflow, serious and critical axe violations, disconnected recovery and keyboard interaction.

| State | Desktop light | Phone dark |
|---|---|---|
| Empty | [1440](screens/empty-1440-light.png) | [390](screens/empty-390-dark.png) |
| Inbox | [1440](screens/inbox-1440-light.png) | [390](screens/inbox-390-dark.png) |
| Contract | [1440](screens/contract-1440-light.png) | [390](screens/contract-390-dark.png) |
| Discount | [1440](screens/discount-1440-light.png) | [390](screens/discount-390-dark.png) |
| History | [1440](screens/history-1440-light.png) | [390](screens/history-390-dark.png) |

Set CHROMIUM to the Chromium 1255 headless shell, AXE_CORE to the axe script and WORK_SHOTS to a fresh output directory. The test must never write into the reference directory.

```sh
cargo test --offline --locked -p fastgentic-sqlite-provider --features audited-workforce,execution-history -- --ignored browser_work --nocapture
```

The initial phone runs showed 42 changed pixels and an unstable dark capture. After allowing the compositor more time to settle, all views passed in 7.71 s with the original difference threshold. These are browser viewports. Native device checks are separate.

On 26 December 2026 the owner approved replacing only the 390 px light
discount reference. The previous comparison found 42 changed pixels,
each differing by at most one RGB level. The 40-pixel limit remains
unchanged. All 40 comparisons passed after this one replacement.
