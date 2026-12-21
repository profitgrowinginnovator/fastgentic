# Fastgentic redesign coordinator launch prompt

Follow the [per-PC approval rule](../../AGENTS.md#owner-approval-for-each-pc).
Show a prototype and obtain design approval before frontend implementation.
For other PCs, give a short scope and verification summary and wait for start
approval. Then finish the approved PC end to end, including independent review
and fixes. Ask again only at a required gate or a genuine blocker. Backlog
approval alone cannot start the next PC.

Open the verified local checkout and follow [AGENTS.md](../../AGENTS.md),
[ORCHESTRATION.md](../../ORCHESTRATION.md), and the current milestone brief.
Verify the branch, accepted prerequisites and existing work before editing.

Deliver and qualify the current milestone locally. Bind independent review
and evidence to the exact candidate. When it passes, archive its brief,
summarise the outcome to the owner and request approval for the next eligible
milestone. Group accepted commits for GitHub delivery. Preserve the
approval gates for protected merges, deployment, and publication.
