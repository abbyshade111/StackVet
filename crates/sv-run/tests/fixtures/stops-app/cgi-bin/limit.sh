#!/bin/sh
# Turns every request for the home page away from now on, as a rate limiter does. Nothing stops.
touch /tmp/limited
echo "Content-Type: text/plain"
echo ""
echo "from now on: limited"
