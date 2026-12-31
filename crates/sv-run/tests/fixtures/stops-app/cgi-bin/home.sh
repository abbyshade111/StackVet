#!/bin/sh
# Its home page, unless it was asked to turn everybody away (`limit.sh`) or to hang (`hang.sh`).
if [ -f /tmp/limited ]; then
  printf 'Status: 429 Too Many Requests\r\nContent-Type: text/plain\r\n\r\nslow down\n'
  exit
fi
[ -f /tmp/hanging ] && sleep 60
echo "Content-Type: text/html"
echo ""
echo "<html><body>stops fixture</body></html>"
