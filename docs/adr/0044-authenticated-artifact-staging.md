# Authenticated artifact staging

## Status

Implemented for the local SDK gateway. Release qualification is pending.

## Decision

The optional `artifact_upload` SDK profile declares a private staging directory,
a pinned local PMD validator executable, and two fixed signed application
routes. The first route derives tenant and actor from the authenticated
execution and checks whether the request is open. The second receives only the
verified digest, byte count, and the request and principal from that exchange.
It checks the current assignment and request again as part of recording the
receipt. The profile must keep both routes out of its public capability map.

The gateway limits decoded uploads to 256 KiB and validates them with the
pinned `pmd check` command before atomically storing the bytes by digest. The
directory is provisioned privately by the local operator, separate from
publication storage. The operator controls the executable and directory for
the lifetime of the process. The validator runs with a deadline, an empty
environment, and muted standard streams. The application execution receives
metadata only. The SDK verifies the returned digest and byte count locally.

Staging occupies at most 1,024 file slots in a dedicated directory owned by
one SDK gateway. A successful check and file write can precede a failed or
revoked receipt attempt. Unreferenced bytes remain private. An operator can
reconcile staging against the system of record with the gateway stopped.
A retry with the same contents does not overwrite existing bytes or create a
second receipt. The staging digest grants neither reading nor publication.

## Qualification still required

Exercise the same transport against an unrelated signed application and
qualify isolated validation and publication before enabling public ingress.
The browser must obtain the request and presentation from the signed
application. Publication must produce a separately authorized immutable
revision and verified renditions.

## Assigned revision imports

A private signed query binds an authorised upload to an operator-enrolled
SHA-256 and format. Ordinary submissions still require PMD validation.
The exception for DOCX applies only to exact assigned bytes. The operator
must assess those bytes before enrolment. The gateway stores the verified
revision under its digest in staging, then in up to four configured sibling
directories for isolated readers and the verified publication directory.
The browser cannot specify paths. Readers mount their own directory read-only.
Each write uses atomic no-clobber installation and compares existing bytes
on retry. Partial copies never confer authority. The signed application
rechecks eligibility before recording the import. Downloads require the
current grant and, for reviewed bytes, the committed import. Include all
mirrors in stopped-session reconciliation. Keep arbitrary DOCX ingestion
disabled pending separate validation and isolation review.

## Client disconnects

A browser can leave the review during an accompanying document list
read. Dropping the HTTP service future used to cancel guest execution
inside a journal write. The local executor now holds a connection slot
until the bounded request handler finishes even if the client disconnects.
A disconnected client must query durable state before resubmitting a
decision. Business cancellation uses the explicit host operation.
This change cannot recover a killed process or an expired host deadline.

The execution transition stream also has a shorter response window
and an independent receiver-close signal. A window expiry or client close
must not drop a guest mid-read. Once the host is ready and session
eligibility checked, move the read and its gate permit into a local task.
The response window still controls what the client may receive. A timed
out observer drops the result, while the admitted read retains the gate
until host completion. This does not change the execution deadline or
allow a timed-out action to be resubmitted.
