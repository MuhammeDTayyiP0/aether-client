#!/bin/sh
set -e

CORE="/opt/Aether/resources/bin/aether-core"
SETCAP=$(command -v setcap 2>/dev/null || true)
[ -z "$SETCAP" ] && [ -x /usr/sbin/setcap ] && SETCAP=/usr/sbin/setcap
[ -z "$SETCAP" ] && [ -x /sbin/setcap ] && SETCAP=/sbin/setcap

if [ -n "$SETCAP" ] && [ -f "$CORE" ]; then
  "$SETCAP" cap_net_admin,cap_net_bind_service+ep "$CORE" 2>/dev/null || true
fi

if [ -d /etc/sysctl.d ]; then
  cat > /etc/sysctl.d/99-aether-vpn.conf <<'EOF'
# Aether VPN TUN policy routing compatibility (RFC 3704 loose reverse path filter)
net.ipv4.conf.all.rp_filter = 2
net.ipv4.conf.default.rp_filter = 2
EOF
  chmod 0644 /etc/sysctl.d/99-aether-vpn.conf 2>/dev/null || true
  [ -w /proc/sys/net/ipv4/conf/all/rp_filter ] && printf '2' > /proc/sys/net/ipv4/conf/all/rp_filter 2>/dev/null || true
  [ -w /proc/sys/net/ipv4/conf/default/rp_filter ] && printf '2' > /proc/sys/net/ipv4/conf/default/rp_filter 2>/dev/null || true
fi

exit 0
