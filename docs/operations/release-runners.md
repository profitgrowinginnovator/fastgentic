# Release runner provisioning

GitHub provisions the public CLI acceptance job on standard Apple Silicon macOS. It downloads the checksum-pinned public SDK engines, builds WASI P3 fixtures from the checkout and tests the CLI archive, web and native consumers. It needs no private fixture directory or release credentials. The SDK candidate step freezes the component identities before profile tests. The archive step compares the tested bytes against that snapshot. The existing native engine qualification and final publication gates still apply separately.

Local assisted house buying needs an operator-controlled Apple Silicon Mac with 16 GiB of physical memory. The human journey and [hosted Rig option](independent-delivery.md#hosted-inference) use standard hosted Apple Silicon. Production requires an encrypted volume, the qualified asset inventory, and the enterprise Lima VM with TLS PostgreSQL and the pinned Podman image. Keep these off shared and pull-request runners.

## Start one attempt

Use a trusted build of the distribution executable on the isolated Mac. Authenticate gh for the repository with permission to read runs, set commit statuses and manage runners. Verify the main workflow dispatch, run ID and full commit ID independently. Use the example or whole-catalogue run for house buying and the separate promotion run for production. Only production needs the following variables. Set FASTGENTIC_QUALIFIED_ASSETS and LIMA_HOME to the provisioned directories or pass --assets and --lima-home. Never give the process a personal workstation directory as a runner workspace.

```sh
cargo build --locked -p fastgentic-distribution
target/debug/fastgentic-distribution provision-release "$RUN_ID" "$HEAD_SHA" --check-only
target/debug/fastgentic-distribution provision-release "$RUN_ID" "$HEAD_SHA"
```

For a disposable fixture, install native Apple Silicon Lima and supply the qualified assets directory containing `qualification.json`. Use the following rehearsal on an active production promotion.

```sh
target/debug/fastgentic-distribution provision-release "$RUN_ID" "$HEAD_SHA" \
  --assets "$FASTGENTIC_QUALIFIED_ASSETS" --temporary-vm --check-only
```

This checks encrypted storage and requires at least 16 GiB free on the volume containing `/private/tmp` before booting a VM with a 12 GiB virtual disk. The command uses the pinned Debian definition with no host mounts, provisions PostgreSQL with TLS and Podman, checks the pinned image, then stops and deletes its own VM. It leaves existing Lima homes alone. The rehearsal neither registers runners nor posts readiness. If cleanup fails, inspect the reported private directory before retrying.

For authorized production qualification omit `--check-only`. Use either
`--temporary-vm` or a prepared `--lima-home`. Prefer the prepared VM when
cold startup could exceed the five-minute readiness window.

Start provisioning when the corresponding run starts. The Mac reports only
the role required by that run. An isolated property run checks readiness
before its build. The full catalogue checks again before assigning the house
journeys. The status is specific to the run, attempt, commit and role. The
launcher independently verifies the queued job and its label, then serves
one job in a fresh private directory. Keep the process running through
completion. The runner receives no signing keys. No persistent agent is
installed.

If readiness expires, inspect job effects and registrations before retrying
the affected job. Each new attempt requires a fresh status and authorization.
Verify the identity and ownership of any stale registration before removing
it. A new main commit invalidates the old authorization. Runs started before
the [delivery split](independent-delivery.md) retain their original workflow
and require the provisioner from their reviewed revision.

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
