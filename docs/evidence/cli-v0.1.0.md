# CLI v0.1.0 qualification

The [release manifest](../../scripts/binstall/v0.1.0.json) records the SHA-256 of the locked dependency graph and the three native executables for each target. The historical PR-11 pins remain available for reproducing the earlier qualification.

| Platform | Executed checks | Result |
| --- | --- | --- |
| Apple Silicon macOS | Extracted release quickstart, signed invocation, checkpoint recovery, canonical rebuild, OCI packaging and negative controls | Passed in 108.548 s |
| x86-64 GNU/Linux under emulation | Same extracted release suite in a Linux guest | Passed in 1219.893 s |
| macOS signed cargo-binstall | Install with signature enforcement, both fare assessments, case lookup across service replacement and duplicate-choice rejection | Passed using a local HTTP distribution endpoint |
| Generated crates.io package | Package and compile the source launcher using cargo publish --dry-run | Passed |

The travel test independently checked that the replay scenario wrote one case and two audit events to the business database. The local distribution check exercises the binaries before registry publication.
