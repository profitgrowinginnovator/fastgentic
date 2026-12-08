# Offline distribution

After building the application and local infrastructure, package with `fastgentic package application.wasm --target oci -o release.oci`. This writes the PR-11 signed OCI artifact layout. It contains the application, infrastructure, route manifests, private runtime and an operator deployment. The release signature covers the layout. It excludes the private signing key and execution database. Install using the [offline operator procedure](../../deployment/README.md).

The public CLI release itself is a relocatable archive. Preserve its layout and verify the checksum against a trusted copy. All P3 components and native composition tools required for hello are bundled. Operator additions must supply their own reviewed registry and hash-pinned components before disconnecting the environment. Failed resolution or signature validation stops the build or invocation.

The CLI release packager accepts `--signing-key FILE` for a detached Ed25519 signature over its checksum file. Obtain the trusted release public key independently. Verify with `openssl pkeyutl -verify -rawin -pubin -inkey release-public.pem -in ARCHIVE.tar.sha256 -sigfile ARCHIVE.tar.sig`, then check the archive hash. PR-13 evidence uses a disposable qualification key. A production release signing identity and distribution licence remain owner decisions.
