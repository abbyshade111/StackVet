#!/bin/sh
# Leaves every request for the home page without an answer from now on. The server still runs.
touch /tmp/hanging
echo "Content-Type: text/plain"
echo ""
echo "from now on: hanging"
