#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
: "${FASTGENTIC_DISTRIBUTION:?supply the compiled Rust artifact inspector}"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp "${1:?supply a compiled Linux fastgentic-cloud-job}" "$stage/"
for job in dispatcher smoke; do
  base='gcr.io/distroless/base-debian13@sha256:b829eafe301110cc1d4e506c54a34d3bec972934911e26c10cbd2900f85ab252'
  image="fastgentic-$job:qualification"
  docker build --build-arg "RUNTIME_BASE=$base" -f "$root/deployment/$job/Dockerfile" -t "$image" "$stage"
  docker save -o "$stage/image.tar" "$image"
  "$FASTGENTIC_DISTRIBUTION" inspect-payload image "$stage/image.tar"
  if [[ $job == dispatcher ]]; then
    id=$(docker run -d -p 127.0.0.1::8080 -e FASTGENTIC_SERVICE_URL=https://qualification.run.app "$image")
    trap 'docker rm -f "$id" >/dev/null; rm -rf "$stage"' EXIT
    if [[ $(docker inspect -f '{{.State.Running}}' "$id") != true ]]; then
      docker logs "$id" >&2
      docker inspect -f '{{.State.ExitCode}} {{.State.Error}}' "$id" >&2
      exit 1
    fi
    port=$(docker port "$id" 8080/tcp | cut -d: -f2)
    for _ in {1..20}; do
      code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 -X POST "http://127.0.0.1:$port/unregistered") && break
      sleep 1
    done
    test "$code" = 404
    docker rm -f "$id" >/dev/null
    trap 'rm -rf "$stage"' EXIT
  fi
  rm "$stage/image.tar"
done
