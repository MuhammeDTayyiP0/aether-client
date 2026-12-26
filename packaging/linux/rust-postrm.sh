#!/bin/sh
set -e

if [ "$1" = "purge" ] || [ "$1" = "remove" ]; then
  # Keep shared TUN sysctl/polkit files if Electron Aether is still installed
  if [ ! -x /opt/Aether/aether ]; then
    rm -f /usr/local/lib/aether/aether-core \
          /usr/local/lib/aether/resolved-polkit.ok \
          /etc/sysctl.d/99-aether-vpn.conf \
          /etc/polkit-1/rules.d/49-aether-resolved.rules 2>/dev/null || true
    rmdir /usr/local/lib/aether 2>/dev/null || true
  fi
fi

exit 0
