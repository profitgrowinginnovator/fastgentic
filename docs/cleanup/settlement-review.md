# Settlement retirement review

On 28 December 2026 the independent reviewer /root/review compared the
prior files at f70c5f7f^ against the original inventory, checked grants
and callers at b83c57a2 and passed scripts/check-house-migration.mjs
with Node 24. The statements had no active SQL grants. The application
retains its operation names. The database, prior artifacts and readers
are unchanged. The following files can remain retired.

- examples/house-buying/portfolio/statements/settlement_open.sql used the same operation name as an application capability. Its actual grant is settlement_check.
- examples/house-buying/portfolio/statements/settlement_receipt.sql is superseded by settlement_result.
- examples/house-buying/portfolio/statements/settlement_record.sql is superseded by settlement_apply.

The settlement probe executes all three replacements on historical and
current detail projections. The recovery suite also verifies cursor backup
and restoration. Protected review authenticates future changes to this
record. The digest check detects drift and cannot authenticate a reviewer.
