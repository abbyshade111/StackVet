#!/bin/sh
# A small app that cannot start without pgvector. It runs in the plain PostgreSQL image, which has a client and a shell, and
# has no pgvector of its own to find by mistake.
set -e
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -c 'create extension vector'
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -c 'create table notes (id serial, about vector(3))' \
  -c 'create index on notes using hnsw (about vector_l2_ops)'
exec nc -lk -p "$PORT" -e sh /app/answer.sh
