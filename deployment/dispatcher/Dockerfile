ARG CLIENT_BASE=docker.io/library/debian@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
ARG RUNTIME_BASE=gcr.io/distroless/base-debian13@sha256:b829eafe301110cc1d4e506c54a34d3bec972934911e26c10cbd2900f85ab252
FROM ${CLIENT_BASE} AS client
RUN apt-get update && apt-get install -y --no-install-recommends postgresql-client && \
    set -eu && set -- /usr/lib/postgresql/*/bin/psql && test "$#" = 1 && \
    install -D "$1" /client/usr/bin/psql && \
    ldd "$1" > /tmp/dependencies && ! grep -q 'not found' /tmp/dependencies && \
    awk '/=> \// {print $3}' /tmp/dependencies | while read -r library; do \
      dest=$(readlink -f "$(dirname "$library")")/$(basename "$library"); \
      install -D "$library" "/client$dest"; \
    done && \
    for notice in /usr/share/doc/*/copyright; do \
      install -Dm644 "$notice" "/client$notice"; \
    done
FROM ${RUNTIME_BASE}
COPY --from=client /client/ /
COPY --chmod=0555 fastgentic-cloud-job /usr/local/bin/fastgentic-cloud-job
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/fastgentic-cloud-job","dispatcher"]
