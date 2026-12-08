# ADR 0010 — Local invoice recommendations and policy knowledge

The invoice application registers separate agent and knowledge implementations alongside the existing flow and system-of-record implementations. Each uses the existing asynchronous component interface. The compiler composes the four kinds into one business component. Operators select the optional local AI infrastructure profile for model access and policy storage. The native host and compiler retain their PR-06A digests.

A signed registration sets a ceiling on each entry's grants. The caller supplies authenticated identity through the host. The knowledge provider filters by tenant and document grants before scoring, uses a versioned read for citations, and requires a separate write grant for ingestion and deletion. An exclusive directory grant serializes local index operations. Tombstones preserve the version sequence. This profile assumes a single host owns each writable directory. The document store supports up to 64 IDs per tenant, including tombstones.

The agent binds the caller's document access to its search request. It checks the authenticated identity and grants again on resume, reads each cited version and emits references. The model may request one additional read of an already retrieved citation. Structured validation and the signed grant chain govern that request. Invoice rules independently require review for large amounts and duplicate or unknown status. The result is a recommendation for a reviewer. There is no payment tool.

The operator runs an isolated Ollama service on a signed loopback endpoint. The infrastructure component checks the local service's model digest, bounds requests and records model and token use. The operator must secure the model service and weight cache. Reading a tag through the same local service is an identity check within that trust boundary. The installation and evaluation scripts separately verify the cached weights. Model generation and inference engines can change across versions, so replay uses the recorded effect receipt.

The durable execution store retains authorized historical effects, including retrieved policy text. Deleting a policy removes it from subsequent searches and reads. Retention and erasure of the execution store are separate operator concerns. The profile supports recommendation-only inference on synthetic invoices. Production model quality and journal retention policy require independent qualification.

### Structured narrative findings

The signed invoice configuration may supply a bounded vocabulary of findings. The model receives the observed invoice narrative in one field and retrieved policy text in another. It selects a finding and an allowed read tool. The provider records its finding with the model receipt. The application independently validates the reported finding against its signed vocabulary and checks that the decision is consistent. A positive finding refers the invoice to review. The signed amount and duplicate controls still apply to invoices with no narrative finding.

Existing configurations can omit the vocabulary and keep their original decision contract. Keep the previous signed application and infrastructure available when resuming an execution pinned to an earlier digest. Both versions use the same asynchronous WIT and durable effect mechanism.
