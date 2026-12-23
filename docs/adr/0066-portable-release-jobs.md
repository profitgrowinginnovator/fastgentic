# Portable release jobs and a one-use Apple Silicon builder

Proposed for review. The owner approved a separate implementation and qualification of Ubuntu jobs and an optional local Apple Silicon release builder. The current release keeps its original workflow.

## Decision

Build the portable P3 catalogue from locked sources on Ubuntu x86_64. Verify the Linux archives independently and pass the resulting digest and artifact to the existing native matrix. Keep native, ABI and signature verification on all six platforms.

The default Apple Silicon installer uses GitHub capacity. An operator can reserve a single attempt of a reviewed main run for an isolated Mac. Only the installer job changes machines. A public PR must never provide the executable to be signed. The release uses the same workflow job and same-run artifact upload. The installer role checks the exact repository, current commit, push, workflow, attempt, unique queued job and exclusive label before work. It requires a separate protected environment for signing.

## Boundaries and recovery

A one-use registration is a scheduling control. The operator must provide a trusted isolated machine. The operator and the machine are trusted for build integrity. A compromised builder could affect the resulting installer. Keep credentials off the machine and release only through protected jobs. The local fallback is opt-in and should stay disabled until a reviewed main run proves admission, native tests, upload, cleanup and downstream verification. Removing the per-attempt selection restores hosted routing on the next attempt. Never replay a publication with an unknown outcome.

See the [operator procedure](../operations/release-runners.md#apple-silicon-installer-fallback).

## Signing evidence on Linux

The protected Ubuntu signer handles data only. The workflow explicitly sets the expected demo target to `macos-aarch64` for receipt signing and package inspection. The signed build stamp, checked-in manifest, qualification record and actual bytes must agree. The target comes from the workflow and cannot be inferred from untrusted input. Native build, cache eligibility, live browser tests, demo publication and public smoke checks continue to use the executing machine's platform. A Linux verification step makes no claim about native Linux demo support.
