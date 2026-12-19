# Private evidence review

Use this signed JSON application with the shared workspace and the
coordinator's private assignment registry. It runs a read-only advisory
request. No answer approves an enquiry or authorises exchange.

* Install grants.sql after the portfolio assignment migration. Install the
  two named statements under the coordinator provider. Grant a reviewer
  access for one accepted revision of an assigned matter. The current
  application pins CASE-01, property-form version 1 and title-register
  version 1. Do not provision another matter against that definition.
* Build with the records, flow and advisory extensions. Restrict grants
  to the permissions in the definition. The model and index use the same
  operator-selected loopback endpoint. The example address in the grant
  is for a local test. Bind the deployment, extension allowlist and
  application grant together before signing.
* With the custodian identity only, verify the document hashes and ACL
  against ../documents/index.json and index the two allowed texts under
  CASE-01-property-form and CASE-01-title-register in an isolated index.
  The application mounts the index read-only. Never grant index:write
  to a workspace principal.
* Expose research_access to assigned workspace readers, and research plus
  conversation:research only to the assigned conveyancer. Keep draft,
  research_check, policy-index and model-compose private. A pending price
  change, grant removal, different revision, withdrawal or exchange blocks
  new research. Access is rechecked before releasing the answer.
* The UI shows the first cited record. The model receipt retains the full
  citation array, model digest and token counts. The application performs
  exact-version retrieval, not a similarity search across the dossier.

Run check.mjs with Node 24 for statement checks. With a prepared synthetic
profile, run sdk/tests/house-research.mjs ROOT OUT and then
sdk/tests/house-research-access.mjs ROOT. The optional --revoke-fixture
argument on the latter deletes the disposable test grant. Keep this test
isolated from retained matters. A fresh multi-application installer and
legal decision workflow are separate release gates.
