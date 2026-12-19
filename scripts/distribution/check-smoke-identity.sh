#!/usr/bin/env bash
# Exercise the production binary against isolated identity and private service peers.
set -euo pipefail
engine=${CONTAINER_ENGINE:-docker}
image=${1:?supply the scanned smoke image}
dispatcher=${2:?supply the scanned dispatcher image}
stage=$(mktemp -d)
network=fg-smoke-test-$$
peer=${network}-peer
cleanup() {
  "$engine" rm -f "$peer" "$network-dispatch" >/dev/null 2>&1 || true
  "$engine" network rm "$network" >/dev/null 2>&1 || true
  "$engine" image rm "$peer" >/dev/null 2>&1 || true
  rm -rf "$stage"
}
trap cleanup EXIT
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj '/CN=Fastgentic isolated test CA' -keyout "$stage/ca.key" -out "$stage/ca.crt" 2>/dev/null
openssl req -new -newkey rsa:2048 -nodes -subj '/CN=qualification.run.app' -keyout "$stage/server.key" -out "$stage/server.csr" 2>/dev/null
echo 'subjectAltName=DNS:run.googleapis.com,DNS:qualification.run.app,DNS:candidate.run.app,DNS:fixture-db' > "$stage/ext"
openssl x509 -req -in "$stage/server.csr" -CA "$stage/ca.crt" -CAkey "$stage/ca.key" -CAcreateserial -days 1 -extfile "$stage/ext" -out "$stage/server.crt" 2>/dev/null
openssl rand -hex 32 | tr -d '\n' > "$stage/gateway-bearer"
chmod 0444 "$stage/gateway-bearer"
"$engine" build -t "$peer" "$(dirname "$0")/cloud-job-fixture"
"$engine" network create --internal "$network" >/dev/null
"$engine" run -d --network "$network" --name "$peer" --network-alias metadata.google.internal --network-alias run.googleapis.com \
  --network-alias candidate.run.app --network-alias qualification.run.app --network-alias fixture-db \
  -v "$stage/gateway-bearer:/fixture/gateway-bearer:ro" -v "$(cd "$(dirname "$0")/../.." && pwd)/deployment/dispatcher/ready.sql:/fixture/ready.sql:ro" -v "$stage/server.key:/tls/server.key:ro" -v "$stage/server.crt:/tls/server.crt:ro" "$peer" >/dev/null
for _ in {1..20}; do
  "$engine" exec "$peer" python3 -c 'import socket; socket.create_connection(("localhost",443),1).close()' >/dev/null 2>&1 && break
  sleep 1
done
# Only the isolated peer and non-root job containers receive this disposable
# fixture. The private staging directory is removed by the EXIT trap.
gateway_file=/fixture/gateway-bearer
gateway_args=(-e "FASTGENTIC_GATEWAY_BEARER_FILE=$gateway_file" -v "$stage/gateway-bearer:$gateway_file:ro")
invoke() {
  local payload
  local host=$1
  shift
  payload=$(printf '{"audience":"https://qualification.run.app","url":"https://%s","smoke":{"capability":"hello.echo","input":{"message":"hello"},"expected":{"message":"hello"}}}' "$host" | openssl base64 -A | tr '/+' '_-')
  "$engine" run --rm --network "$network" -e FASTGENTIC_SERVICE_RESOURCE=projects/synthetic/locations/test/services/qualification \
    "$@" -e "FASTGENTIC_SMOKE=$payload" -v "$stage/ca.crt:/etc/ssl/certs/ca-certificates.crt:ro" "$image"
}
if invoke candidate.run.app >"$stage/missing" 2>&1; then exit 1; fi
grep -F 'configure the gateway bearer secret file' "$stage/missing"
invoke candidate.run.app "${gateway_args[@]}" | grep -F 'Private invocation verified hello.echo fixture-1'
if invoke unrelated.run.app "${gateway_args[@]}" >"$stage/rejected" 2>&1; then exit 1; fi
grep -F 'endpoint differs from bound service' "$stage/rejected"

"$engine" run -d --network "$network" --name "$network-dispatch" --network-alias dispatcher \
  "${gateway_args[@]}" -e FASTGENTIC_SERVICE_URL=https://qualification.run.app -e PGHOST=fixture-db -e PGUSER=reader \
  -e PGDATABASE=postgres -e PGPASSWORD=isolated-fixture-only -e PGSSLROOTCERT=/etc/ssl/certs/ca-certificates.crt \
  -v "$stage/ca.crt:/etc/ssl/certs/ca-certificates.crt:ro" "$dispatcher" >/dev/null
"$engine" exec "$peer" python3 -c '
import http.client, json, time
for attempt in range(20):
    try:
        client = http.client.HTTPConnection("dispatcher",8080,timeout=10)
        client.connect()
        break
    except OSError:
        time.sleep(1)
for expected in [1,0]:
    client.request("POST","/tick",body=b"")
    response = client.getresponse()
    assert response.status == 200 and json.load(response) == {"dispatched":expected}, response.status
    client.close()
print("Native dispatcher read the TLS PostgreSQL ready view and dispatched 1 then 0.")
'
