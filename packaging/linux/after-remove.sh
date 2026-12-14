#!/bin/sh
set -e

rm -f /etc/sysctl.d/99-aether-vpn.conf /usr/local/lib/aether/aether-core 2>/dev/null || true
rmdir /usr/local/lib/aether 2>/dev/null || true

exit 0
