# Shared exchange rule

The portal no longer installs examples/house-buying/portal/exchange-set.sql.
The coordinator owns the readiness view and exchange command. Federation adds
two current legal leases to that view. Existing signed installations keep
their original schemas and commands together. Use a fresh package for the
new pair. Do not swap a statement into a running historical database.

Independent reviewer /root/review approved all seven SQL retirements with
the revised scripts/check-house-migration.mjs against fc98db26. Node 24.18.0
passed all 256 readiness combinations, lease denial and renewal, settlement
replay and three portfolio recovery cases. No active caller remained.
