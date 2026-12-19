# 0049 Native engine qualification

Proposed for review with the release PR. This revises the native engine
selection in [ADR 0021](0021-native-operations.md).

## Decision

The release builder must bind its host and compiler to the same source
revision and locked dependency graph on every supported architecture.
The prior seed installers contain older execution, compiler and dependency
code. Reusing their executables would omit changes even if CLI tests pass.

A separate read-only workflow checks out one literal commit on clean
native runners. It uses the pinned Rust toolchain and locked workspace,
checks the native target, builds both binaries and exercises their help
commands. It has no signing access or shared build cache. A maintainer
verifies provenance and records the run and the twelve file hashes for
review. The release builder never learns its expected hashes from the
download it is about to package.

The publisher checks source drift, the independent Windows ownership
inventory, guest sources and all six pin pairs. It verifies the selected
executables before and after copying them into a private staging tree.
All installers also receive the same pinned Linux amd64 host for cloud
packaging. The stock guest payload and auxiliary tools retain their
existing checksummed sources. No guest ABI, execution grant or signature
policy changes. A native build alone cannot qualify an application.

## Consequences

The release workflow still runs installed CLI, service, travel, buyer,
demo and signing gates. Missing or expired artifacts block construction.
Refresh the full inventory through [the operating procedure](../operations/native-engines.md)
before another build. Published signed installers remain independent of
CI artifact retention. Rollback uses the previous signed distribution,
preserving application digests and retained session data.
