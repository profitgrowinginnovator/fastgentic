# Fastgentic design system and visual quality contract

## Product ambition

The examples must look and feel like modern premium business software, not a developer test harness. A user should prefer the Fastgentic conversation/workspace to a traditional form-heavy portal. Beauty is a functional requirement: clear hierarchy, confidence, accessibility, ease of action and fast feedback. The same renderer, design tokens and component catalogue must deliver this across all domains. Never implement an attractive one-off frontend to pass a demo.

## Shared visual system

- Use the actual pinned Vercel JSON-render React renderer with approved upstream components and reusable shadcn-compatible business components where supported. Avoid parallel renderers, arbitrary generated CSS or HTML, or bespoke example styles.
- Establish a coherent neutral palette, single primary accent, semantic success/warning/error colours and dark/light themes with contrast verified. Allow branding through safe theme tokens. Use readable system typography, tabular numerals for money, restrained borders/shadows, consistent 4/8-point spacing, generous whitespace, predictable radii, and an accessible icon set. Avoid excessive cards, gradients, decorative noise, or dashboard clutter.
- Design one responsive chat/workspace shell: conversation history, optional sidebar/task inbox, composer with attachments, clear streaming and stop control, rich message content, context actions, citations, notifications and recoverable errors. Full page and embeddable widget share the same catalogue. No raw JSON, CLI tokens, unlabelled execution IDs or implementation jargon in the primary end-user view. Expose diagnostic receipts in expandable details.
- Use high-level components: sortable paged tables with aligned numeric values, labelled responsive charts and accessible summaries, timelines with current stage and pending decisions, readable financial breakdowns, document viewers/comparison with precise changes, explicit signing intent and review, useful approvals and task inboxes. Render nested compositions with appropriate hierarchy. One principal action per context; secondary actions subordinate; destructive/irreversible operations confirm and state consequences.
- Every state designed: initial/loading/skeleton, streaming, empty, partial, stale, offline/reconnect, error, unauthorised, unsupported version, complete. Avoid layout jumps, inaccessible spinners or false success. Never invent metrics, chart values, citations, dates or document receipts.
- Ensure keyboard navigation, visible focus, screen-reader labels/live regions, reduced motion, WCAG 2.2 AA target, localisation and long text handling. At 320 CSS px no unintended horizontal scroll; wide tables and documents may use intentional contained scrolling with accessible alternatives. Native equivalents use platform conventions; fallback honestly.

## Flagship example design direction

| Example | Distinctive experience (composed from shared components) |
|---|---|
| Hello | Minimal tasteful welcome card, input and answer; developer receipts secondary |
| Invoice | Finance summary, searchable line items, evidence, clear approval decision, task inbox |
| Onboarding | Step-by-step progress, checklist, forms and document uploads, clear pending action |
| Network | Interactive topology, incident table, risk/impact summary, citations and remediation approval |
| Travel | Compare alternatives with cost/time/policy, easy selection, itinerary, approval and booking status |
| House buying | Property summary, milestone timeline, mortgage/deposit chart, document comparison/signing, independent participant tasks, clear next steps and evidence |
| Explorer | Clean operator dashboard, execution graph, filterable timelines, artifact inspection, real metrics and scoped controls |

## Visual acceptance gates (RD-8 onward)

Use actual running backend-generated specs and actual renderer output, not static image mockups. A generic visual gallery can use clearly labelled fixtures to cover states not easily reproduced live. Capture screenshots at 1440x900, 1024x768 and 390x844 CSS px (also check 320 px reflow), light and dark, plus representative React Native screen captures on qualified devices. Exercise keyboard and assistive technology where feasible. Review desktop, compact widget and mobile flows. Stabilise clock, data and fonts in visual regression fixtures only; do not mask real failures. Include screenshots of nested card/table/chart, human approval, signing, citation, error, loading and reconnect. Compare baseline diffs with explicitly approved changes; never update snapshots merely to silence tests.

Automate Playwright screenshots and accessibility checks (axe or equivalent), theme and viewport tests, malicious/oversize spec tests, truncation and overflow checks; ensure semantic chart alternatives. Capture genuine screenshot evidence linked to exact release/commit and test run. No serious/critical automated accessibility violations in qualified views; manual review for keyboard, contrast and semantics, as automated checks alone cannot certify WCAG compliance. Use product/design review for hierarchy, consistency, clarity and aesthetics; automated snapshots alone cannot establish beauty. The milestone is not done if the experience still looks like a debug console or if it requires application-specific React/CSS. Document reviewed exceptions and resolution criteria.

## Beauty must survive change

During the final JSON-only challenge, add a chart, approval and signing panel, change the order/layout, and switch brands using approved JSON/theme configuration. Demonstrate these updates on the identical frontend asset digest, without editing React or CSS. The resulting interface must remain polished, responsive, accessible and secure. Preserve versioned component compatibility for older in-flight executions.
