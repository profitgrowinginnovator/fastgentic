#!/bin/sh
# Run only in the disposable, mount-free PR-10 qualification VM.
set -eu
cloud-init status --wait || test "$?" -eq 2
apt-get update -qq
DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends postgresql-17 pgbouncer openssl ssl-cert
pg_conftool 17 main set listen_addresses localhost
pg_conftool 17 main set port 49370
install -d -m 0700 -o postgres -g postgres /var/lib/postgresql/pr10-tls
# This directory belongs only to the disposable qualification fixture.
if ! openssl x509 -in /var/lib/postgresql/pr10-tls/ca.crt -checkend 3600 -noout >/dev/null 2>&1 ||
   ! openssl x509 -in /var/lib/postgresql/pr10-tls/server.crt -checkend 3600 -noout >/dev/null 2>&1; then
    runuser -u postgres -- sh -eu <<'PKI'
umask 077
cd /var/lib/postgresql/pr10-tls
openssl req -x509 -newkey rsa:2048 -nodes -days 7 -subj /CN=PR10-fixture-CA -addext 'basicConstraints=critical,CA:TRUE' -keyout ca.key -out ca.crt >/dev/null 2>&1
openssl req -new -newkey rsa:2048 -nodes -subj /CN=localhost -keyout server.key -out server.csr >/dev/null 2>&1
cat > server.ext <<'EXT'
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
subjectAltName=DNS:localhost,IP:127.0.0.1
EXT
openssl x509 -req -in server.csr -CA ca.crt -CAkey ca.key -CAcreateserial -days 2 -extfile server.ext -out server.crt
PKI
fi
pg_conftool 17 main set ssl_cert_file /var/lib/postgresql/pr10-tls/server.crt
pg_conftool 17 main set ssl_key_file /var/lib/postgresql/pr10-tls/server.key
pg_conftool 17 main set ssl on
pg_ctlcluster 17 main restart
runuser -u postgres -- psql -p 49370 -XAtqc "SELECT version(),current_setting('ssl')"
