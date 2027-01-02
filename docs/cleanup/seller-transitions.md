# Seller enquiry transitions

The versioned attachment binding and the receipt projection determine the
permitted change. A new response needs the latest attachment and further
decisions must cite the exact existing digest. Preserve prior installations.

- examples/house-buying/sellerfirm/statements/accept_write.sql
- examples/house-buying/sellerfirm/statements/authorise_write.sql
- examples/house-buying/sellerfirm/statements/reopen_write.sql
- examples/house-buying/sellerfirm/statements/respond_write.sql

Run scripts/check-seller-recovery.mjs to compare the four original hashes
and verify invalid attachments, replay, rollback and re-opening the six
immutable revisions. Independent reviewer /root/review checks the changes.
