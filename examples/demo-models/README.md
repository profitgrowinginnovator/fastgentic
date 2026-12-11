# Qualified model metadata

These are exact OCI manifest/configuration snapshots, not model weights or a new model. Their hashes match the existing PR-20 inference evidence. The registry no longer serves the qualified Gemma manifest at `gemma3:latest`, and manifest-by-digest lookup returns 404. Its original immutable model blobs remain available.

Public packages authenticate these small snapshots. Preparation verifies their exact hashes, then obtains every weight/template/licence/parameter layer by digest from the manufacturer's registry. It never substitutes the registry's newer `latest` model. The complete Gemma content is 3,338,802,660 bytes; all-minilm is 45,961,703 bytes. Native shared caching can reuse the small metadata objects and common layers. Model licences and download consent still apply.

Keep these files byte-for-byte; `.gitattributes` disables text conversion. A model update requires new explicit pins and real inference qualification, not editing a hash to make a failed test pass.
