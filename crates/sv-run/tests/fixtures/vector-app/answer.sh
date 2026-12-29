#!/bin/sh
# One request: a note is added, and the one nearest to its own place is asked for, which has to be it.
read -r method path rest
while read -r line && [ "$line" != "$(printf '\r')" ]; do :; done
psql "$DATABASE_URL" -q -c "insert into notes (about) select array[count(*)::int, 0, 0]::vector from notes"
nearest=$(psql "$DATABASE_URL" -tA -c "select id from notes order by about <-> (select array[count(*)::int - 1, 0, 0]::vector from notes) limit 1")
printf 'HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\npgvector %s' "$nearest"
