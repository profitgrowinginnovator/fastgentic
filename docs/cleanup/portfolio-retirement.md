# Portfolio reader retirement

On 30 December 2026 /root/review checked the staged changes against
a849c1ec and independently ran scripts/check-house-migration.mjs.
The current signed portfolio grants only the price-aware detail reader.
These earlier projections had no grant and served only synthetic probes.

- examples/house-buying/portfolio/statements/matter_detail.sql
- examples/house-buying/portfolio/statements/matter_detail_tasks.sql
- examples/house-buying/portfolio/statements/matter_detail_sale.sql

The [reference hashes](portfolio-views.json) cover all 28 matters and
five tenant and actor pairs. To reproduce them at a849c1ec, hash the
UTF-8 JSON.stringify output of views(pinned, reader) with SHA-256.
Collect the column names from the first buyer detail. For the upgrade
hash, set next_step on each visible sale-0 detail to the current
“A revised offer is awaiting a decision. Exchange is paused.” message.
No other field changes. Denied cases remain absent.

The recovery suite checks all original rows and their IDs after an
interruption and a restore. It runs the current reader on upgraded
copies, including a fresh retry from the restored backup. The original
database stays byte-identical. Old sessions must retain their original
installed statements, signed artifacts and grants. This suite does not
reconstruct a missing historical installation.
