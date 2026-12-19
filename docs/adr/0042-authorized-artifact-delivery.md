# 0042. Authorized artifact delivery from signed reads

Status: Proposed

Published document bytes are served through the authenticated workspace
gateway. A profile may bind a signed read capability to the artifact
endpoint and name a private directory beneath the deployment profile.
The capability authorizes the current principal for the requested object
and returns its digest, byte count and media type. The gateway never
accepts a caller-supplied path or uses a digest from the request to open
a file. It opens the content-addressed object only after a completed
authorization receipt and verifies its size and SHA-256 before any bytes
are returned.

The capability authorizes each page or download anew. Retained execution
receipts contain metadata. The authorized bytes travel in the bounded
HTTP response, outside execution history. Previously published
applications can retain historic content in their older receipts and
need a separate retention policy.

The first provider supports read-only private local publication files
up to four MiB. Responses are attachment-only, uncached and
content-type checked. The catalogue viewer presents rendered SVG as
images. The authoring pipeline produces the printable HTML export.
The endpoint adds no guest ABI or filesystem scope. Managed object
storage and authenticated publication writes need independent
qualification.
