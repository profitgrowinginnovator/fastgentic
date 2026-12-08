#!/bin/sh
set -eu
set -- /usr/lib/postgresql/*/bin/initdb
test "$#" = 1
bin=$(dirname "$1")
db=/tmp/qualification-db
install -d -o postgres -g postgres "$db"
runuser -u postgres -- "$bin/initdb" -D "$db" -A trust > /dev/null
install -m600 -o postgres -g postgres /tls/server.key "$db/server.key"
install -m644 -o postgres -g postgres /tls/server.crt "$db/server.crt"
printf '%s\n' 'local all all trust' 'hostssl all reader 0.0.0.0/0 scram-sha-256' > "$db/pg_hba.conf"
runuser -u postgres -- "$bin/pg_ctl" -D "$db" -o "-k /tmp -h 0.0.0.0 -c ssl=on" -l "$db/server.log" -w start > /dev/null
psql -h /tmp -U postgres -v ON_ERROR_STOP=1 -q <<'SQL'
CREATE ROLE reader LOGIN PASSWORD 'isolated-fixture-only';
CREATE SCHEMA fastgentic_state;
CREATE TABLE fastgentic_state.executions(id text, rowid int, tenant text, status text, record jsonb);
INSERT INTO fastgentic_state.executions VALUES ('fixture-1',1,'synthetic','Runnable','{"actor":"operator"}');
SQL
psql -h /tmp -U postgres -v ON_ERROR_STOP=1 -v reader=reader -v tenant=synthetic -v actor=operator -f /fixture/ready.sql >/dev/null
exec python3 /peer.py
