#!/bin/sh
# A small app that cannot start without its PostgreSQL. It runs in the PostgreSQL image, which has a client and a shell.
set -e
psql "$DATABASE_URL" -q -v ON_ERROR_STOP=1 -c 'create table visits (at timestamptz default now())'
exec nc -lk -p "$PORT" -e sh /app/answer.sh
