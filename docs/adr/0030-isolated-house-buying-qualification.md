# Isolated House Buying qualification

The full House Buying journey documents a 16 GiB physical-memory requirement.
GitHub's standard public macOS ARM runner provides 7 GB. The hosted journey
reached real gift intake but timed out awaiting legal review; the full journey
passed on the native 16 GiB machine. This establishes an unsupported resource
configuration, without claiming memory alone explains every timeout.

Keep the other four website journeys on hosted runners. Give House Buying a
run-specific label and a separately admitted native ephemeral runner with no
default labels. Admit only the exact current trusted branch/head and one queued
House Buying job. Verify actual physical memory and the pinned official runner
archive before registration. Use a fresh private home, bounded subprocesses,
cleanup on failure, and the actual GitHub job conclusion. Never assign production
or legacy labels to this runner. The production qualification gate is unchanged.

The catalog also enforces the memory floor before starting services, so an
unsupported machine fails immediately rather than spending minutes in inference.

Validation: distribution formatting, Clippy with warnings denied, and 30 unit
tests passed. Six tool-dependent unit tests and two external integration tests
remain explicitly ignored in the default test command. Workflow actionlint
passes. Actual hosted qualification remains required before publication.

Runner specifications: https://docs.github.com/en/actions/reference/runners/github-hosted-runners
