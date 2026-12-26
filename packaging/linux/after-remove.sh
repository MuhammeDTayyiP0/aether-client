#!/bin/sh
set -e

# Keep shared TUN sysctl/polkit files if aether-rs is still installed
if [ ! -x /usr/lib/aether-rs/aether-rs ]; then
  rm -f /etc/sysctl.d/99-aether-vpn.conf \
        /etc/polkit-1/rules.d/49-aether-resolved.rules \
        /usr/local/lib/aether/aether-core \
        /usr/local/lib/aether/resolved-polkit.ok 2>/dev/null || true
  rmdir /usr/local/lib/aether 2>/dev/null || true
fi

exit 0
