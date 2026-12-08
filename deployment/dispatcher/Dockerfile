# The build context contains the Linux Rust job binary. RUNTIME_BASE is a pinned Debian image.
ARG RUNTIME_BASE
FROM ${RUNTIME_BASE}
RUN apt-get update && apt-get install -y --no-install-recommends postgresql-client ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --chmod=0555 fastgentic-cloud-job /usr/local/bin/fastgentic-cloud-job
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/fastgentic-cloud-job","dispatcher"]
