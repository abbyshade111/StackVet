#!/bin/sh
# A small app that keeps its count in Redis, and stops it when asked for /stop or as an MCP server (backlog 1050).
exec nc -lk -p "$PORT" -e sh /app/answer.sh
