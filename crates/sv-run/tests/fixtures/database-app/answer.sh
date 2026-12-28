#!/bin/sh
# One request: a visit written to PostgreSQL by the names of its parts, and counted in Redis.
read -r method path rest
while read -r line && [ "$line" != "$(printf '\r')" ]; do :; done
psql "$DATABASE_URL" -q -c 'insert into visits default values'
visits=$(PGPASSWORD="$APP_DB_PASSWORD" psql -h "$APP_DB_HOST" -U sv -d app -tA -c 'select count(*) from visits')
hits=$(printf 'INCR hits\r\nQUIT\r\n' | nc "$REDIS_HOST" "$REDIS_PORT" | head -n 1 | tr -d ':\r')
printf 'HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\npostgres %s, redis %s' "$visits" "$hits"
