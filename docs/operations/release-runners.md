# Release runner provisioning

GitHub provisions the public CLI acceptance job on standard Apple Silicon macOS. It downloads the checksum-pinned public SDK engines, builds WASI P3 fixtures from the checkout and tests the CLI archive, web and native consumers. It needs no private fixture directory or release credentials. The SDK candidate step freezes the component identities before profile tests. The archive step compares the tested bytes against that snapshot. The existing native engine qualification and final publication gates still apply separately.

Two qualification jobs need an operator-controlled Apple Silicon Mac. House buying checks for 16 GiB of physical memory. Production requires an encrypted volume, the qualified asset inventory, and the enterprise Lima VM with TLS PostgreSQL and the pinned Podman image. Keep these off shared and pull-request runners.

## Start one attempt

Use a trusted build of the distribution executable on the isolated Mac. Authenticate gh for the repository with permission to read runs, set commit statuses and manage runners. Verify the main push and full commit ID independently. Set FASTGENTIC_QUALIFIED_ASSETS and LIMA_HOME to the provisioned directories or pass --assets and --lima-home. Never give the process a personal workstation directory as a runner workspace.

```sh
cargo build --locked -p fastgentic-distribution
target/debug/fastgentic-distribution provision-release "$RUN_ID" "$HEAD_SHA" --check-only
target/debug/fastgentic-distribution provision-release "$RUN_ID" "$HEAD_SHA"
```

For a disposable fixture, install native Apple Silicon Lima and supply the qualified assets directory containing `qualification.json`. Use the following rehearsal on an active main push.

```sh
target/debug/fastgentic-distribution provision-release "$RUN_ID" "$HEAD_SHA" \
  --assets "$FASTGENTIC_QUALIFIED_ASSETS" --temporary-vm --check-only
```

This checks encrypted storage and requires at least 16 GiB free on the volume containing `/private/tmp` before booting a VM with a 12 GiB virtual disk. The command uses the pinned Debian definition with no host mounts, provisions PostgreSQL with TLS and Podman, checks the pinned image, then stops and deletes its own VM. It leaves existing Lima homes alone. The rehearsal neither registers runners nor posts readiness. If cleanup fails, inspect the reported private directory before retrying.

For an authorized release omit `--check-only` and start at the beginning of the main run so the VM is ready before the readiness deadline. This creates a fresh VM and keeps it for the attempt. Use either `--temporary-vm` or `--lima-home`. A failed production preflight still allows an eligible house runner to start.

No persistent agent is installed. The preflight validates available roles and the runner archive. It returns nonzero for partial readiness. Running without `--check-only` advertises each available role through a commit status scoped to this run and attempt. It waits for the exact jobs, prepares a new private directory per job, and runs the existing single-use launchers sequentially. Both jobs use run-specific labels without default runner labels. Each launcher still checks GitHub admission independently. Readiness cannot sign or approve a release. Successful completion of both qualification jobs can allow the existing main publication workflow to continue, so only start the command for an authorized release.

The hosted readiness jobs allow five minutes for the Mac to report. If a prerequisite is missing, correct it, choose **Re-run failed jobs** and start the command for the new attempt. If the machine stops after reporting readiness, restart the command against the same active attempt after checking job results, outstanding effects and runner registrations. Do not replay uncertain effects. Do not rerun successful publication work. A failed or cancelled attempt can leave a stale runner registration. Verify the runner ID and ownership before removing it. A new main commit invalidates the old authorization.

The standalone website workflow does not authorize main publication. Only the trusted Publish Fastgentic workflow on main can use automated provisioning. Workflow definitions are pinned when a run starts. Older queued runs retain their original labels and prerequisites.

## Apple Silicon installer fallback

Use this only on an approved, isolated Apple Silicon Mac with 16 GiB of RAM, an awake host, the pinned native Rust toolchain and sufficient free disk. Use a dedicated account without personal data. Keep the runner off untrusted networks and never give it signing keys. A temporary home and a single-job label govern scheduling. They do not sandbox the host. Follow [GitHub's runner security guidance](https://docs.github.com/en/actions/reference/security/secure-use).

When GitHub cannot allocate a hosted Mac for the Apple Silicon installer, identify the failed **Publish Fastgentic** main push. Verify that the installer did not upload a binary and there are no uncertain publication effects. Coordinate with the house and production operators so no other runner is registered at pickup.

1. Verify the main SHA, run ID and next attempt. Set the repository Actions variable `FASTGENTIC_MAC_ARM_RUN` to the exact pair `RUN_ID/ATTEMPT`, for example `123456/2`. Use a fresh value for each retry.
2. Rerun only the failed Apple Silicon installer job. Confirm that the queued job requests the single label `fastgentic-mac-build-RUN_ID-ATTEMPT`. A queued hosted job cannot change labels in place. If the label is absent, leave the runner offline.
3. Use a trusted build of the distribution command. Check admission, then serve one approved job.

```sh
target/debug/fastgentic-distribution run-isolated-mac-build "$RUN_ID" "$HEAD_SHA" --attempt "$ATTEMPT" --check-only
caffeinate -i target/debug/fastgentic-distribution run-isolated-mac-build "$RUN_ID" "$HEAD_SHA" --attempt "$ATTEMPT"
```

4. Remove the variable and confirm the ephemeral registration is gone. Verify the job, engine receipt and binary artifact in that same run. On interruption verify both registration and upload state before retrying. A changed SHA, run or attempt requires fresh verification.

This role builds and tests the installer from the reviewed source using the same pinned engines, catalogue digest and ingress artifact as the hosted job. It skips shared Rust compilation caches. GitHub receives the unsigned installer and its evidence via the normal workflow upload. The protected hosted signing and publication jobs remain separate. The role cannot supply an engine pin, run a pull request, sign a release or substitute a file from a developer checkout.

## Jobs that run on Ubuntu

The installer catalogue uses a checksum-pinned WASI SDK and wasm-tools on Ubuntu x86_64. Only the two verified download archives are cached. Pull request checks can build a catalogue but each release regenerates its own copy. Ubuntu also seals and inspects the demo records using the Apple Silicon target declared in the workflow. An invalid target, mismatched record, missing demo, expired qualification or changed runtime stops signing.

The demo factory and browser journeys still execute Apple Silicon products. The public acceptance job launches the packaged CLI on a Mac. The iOS simulator requires Xcode. The Intel and Apple Silicon native builds remain independent, as do the Windows and Linux native targets.
