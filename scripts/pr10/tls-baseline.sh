#!/bin/sh
# Service qualification, inside the disposable enterprise VM.
set -eu
umask 077
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cert=$(pg_conftool 17 main show ssl_cert_file | cut -d= -f2- | tr -d " '")
name=$(openssl x509 -in "$cert" -noout -subject -nameopt RFC2253 | sed 's/^subject=CN=//')
test -n "$name"
openssl s_client -starttls postgres -connect 127.0.0.1:49370 -CAfile /var/lib/postgresql/pr10-tls/ca.crt -verify_hostname "$name" -verify_return_error -brief </dev/null >"$tmp/good" 2>&1
grep 'Verification: OK' "$tmp/good"
if openssl s_client -starttls postgres -connect 127.0.0.1:49370 -CAfile /var/lib/postgresql/pr10-tls/ca.crt -verify_hostname unrelated.invalid -verify_return_error -brief </dev/null >"$tmp/name" 2>&1; then exit 1; fi
grep 'hostname mismatch' "$tmp/name" | head -1
openssl req -x509 -newkey ed25519 -nodes -keyout "$tmp/key" -out "$tmp/other" -subj /CN=Unrelated -days 1 >/dev/null 2>&1
if openssl s_client -starttls postgres -connect 127.0.0.1:49370 -no-CApath -no-CAstore -CAfile "$tmp/other" -verify_return_error -brief </dev/null >"$tmp/chain" 2>&1; then exit 1; fi
grep -E 'self-signed certificate|unable to get local issuer certificate|unable to verify' "$tmp/chain" | head -1
dpkg-query -W -f='${Package} ${Version}\n' postgresql-17 pgbouncer openssl
