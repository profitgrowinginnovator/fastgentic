# Two-party tracked document review

Install the assignments migration in the case coordinator after the portfolio membership migration.
The operator provisions an immutable assignment for the original and
reviewed DOCX or PMD hashes at the accepted offer revision. The signers need
current matter assignments. A pending offer, exchange, withdrawal,
payment hold, expiry or revocation disables the task. A new subject
requires revoking the old assignment and issuing a new task ID.

Bind signature_tasks, sign_revision and countersign_revision as the
only public capabilities. Bind the seven named SQL statements to the
existing coordinator SQL route. Keep signature_check, signature_record
and both attest routes private. The author gets the sign delivery scope
and author_attest route. The peer gets countersign and peer_attest.
Use distinct keys, separate read-only identity directories and separate
read-only copies of the exact document bytes per route. The runtime
locks all mounted directories exclusively, including read-only mounts.
See [the provider contract](../../../components/providers/attestation/README.md).

Both signers can download the exact original and reviewed files in the
shared workspace. The author must first upload the assigned reviewed
revision. The server checks the bytes against the operator-enrolled hash
and rechecks the task before issuing the import receipt. A separate
private route verifies the receipt remains bound to the same assignment
during signing. Expand the file fingerprints to check the two hashes.
For DOCX the comparison lists tracked text insertions and deletions.
For PMD it shows the changed body lines between the common prefix and
suffix. Other changes require inspection of the files. The input limit
is 256 KiB. The paired DOCX reader limits archives to 64 entries
and a 64 KiB document XML part. Reversing tracked text must restore the original paragraph text. This is a controlled revision exchange,
not general ingestion of arbitrary Word documents.

Set artifact_upload.revision.authorize to the private revision_open
route and artifact_upload.revision.record to revision_record. Keep
both out of public aliases. Bind artifact_read to the separate verified
publication directory with the original files. Configure revision.mirrors for separate read-only signer mounts and seed only the originals there. The normal
PMD submission routes remain separate. See the
[workspace binding declarations](../../../sdk/tests/fixtures/house-review/bindings.json).
Only the author can import the reviewed file. Neither party can read a
reviewed file until the import is recorded. Neither can use these routes
once their part of the task has ended.

The test uses the LibreOffice
fixtures in ../buyerlegal/documents and two validated PMD revisions
in documents/. The DOCX changes the inspection period and the PMD changes
the completion term, each from ten to fifteen working days. Each has a distinct task ID and explicit format. Never
substitute a preview, exported PDF or converted representation for the
reviewed bytes. Regenerate test PMD with the pinned pmd compile command
and validate it with pmd check before provisioning new hashes.

The first receipt enables the second review. The second signer verifies the first signature and
binds the complete prior proof into a new signed receipt. These
detached receipts do not modify the DOCX or PMD files. The assignment
database contains no private key. This local test uses one workspace
tenant and two authorised principals. The separate [delivery application](delivery/README.md) verifies
acknowledgements from an independent local recipient.

Run check.mjs with Node 24 for transaction checks. For a clean
prepared synthetic profile, run sdk/tests/house-signing.mjs ROOT OUT.
The browser test needs two local invitations and public-signers.json
containing both public assignments. It reads only public keys and
verifies detached proofs independently with Node crypto.

### Offline restart test

Use a trusted development deployment containing the signed application,
two signed attestor routes, SQL and execution store. Only the release
paths, resource settings and trust configuration are reused. Run from
the repository root with Node 24 and a compatible release host.

```sh
fixture=$(node sdk/tests/house-signing-fixture.mjs "$DEPLOYMENT")
node sdk/tests/house-signing-host.mjs "$HOST" "$fixture" "$fixture/public-signers.json"
```

The fixture creates new ephemeral identities, one synthetic matter and a
fresh database under the OS temporary directory. Keep this directory
private and discard it after the test. The client simulates the two
decisions via the trusted offline CLI and restarts the host on every
step. It reads task inputs and verifies receipts directly in the test
database. Never point it at a live sale. Start with a new fixture for
each run. Neither this tool nor its generated profiles ship in the app.

### Automatic delivery in 0.3.0

Apply the additive assignment schema and install the [delivery
schema and bindings](delivery/README.md) before opting a task into
signature_dispatch. Existing tasks default to manual delivery. Deploy
the matching signature_result statement and signed release together.
Keep the old statements with pinned older deployments. The changed
statement binds both the counter flag and task identifier.

Only a newly committed countersignature on an opted-in task starts
delivery. The signed flow checks the pending pair and passes the exact
proofs to the transport provider. After a verified reply the same flow
records the acknowledgement using the signed delivery application.
A signature is independent of delivery. Check delivery_receipt before
relying on receipt by the other firm.
