ARG RUNTIME_BASE
FROM ${RUNTIME_BASE}
COPY --chmod=0555 fastgentic-cloud-job /usr/local/bin/fastgentic-cloud-job
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/fastgentic-cloud-job","smoke"]
