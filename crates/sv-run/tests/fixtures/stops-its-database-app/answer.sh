#!/bin/sh
# One request. With its database gone it answers 500, as many apps do, on its health path too.
read -r method path rest
while read -r line && [ "$line" != "$(printf '\r')" ]; do :; done
case "$path" in
# Redis hangs up a moment before its container has ended, and `sv` looks at the container as soon as this has answered:
# so, only where there was a Redis to stop, the answer waits until it is over.
/stop | /mcp) redis-cli -h "$REDIS_HOST" ping >/dev/null 2>&1 && {
    redis-cli -h "$REDIS_HOST" shutdown nosave >/dev/null 2>&1
    sleep 2
} ;;
esac
hits=$(timeout 3 redis-cli -h "$REDIS_HOST" incr hits 2>/dev/null)
case "$hits" in
'' | *[!0-9]*) printf 'HTTP/1.0 500 Internal Server Error\r\nContent-Type: text/plain\r\n\r\nno database' ;;
*) printf 'HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\nredis %s' "$hits" ;;
esac
