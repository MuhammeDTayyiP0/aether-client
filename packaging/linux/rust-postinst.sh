#!/bin/sh
set -e

CORE="/usr/lib/aether-rs/resources/bin/linux/aether-core"
SETCAP=$(command -v setcap 2>/dev/null || true)
[ -z "$SETCAP" ] && [ -x /usr/sbin/setcap ] && SETCAP=/usr/sbin/setcap
[ -z "$SETCAP" ] && [ -x /sbin/setcap ] && SETCAP=/sbin/setcap

if [ -n "$SETCAP" ] && [ -f "$CORE" ]; then
  "$SETCAP" cap_net_admin,cap_net_bind_service+ep "$CORE" 2>/dev/null || true
fi

if [ -d /etc/sysctl.d ]; then
  cat > /etc/sysctl.d/99-aether-vpn.conf <<'SYSCTL_EOF'
# Aether VPN TUN policy routing compatibility (RFC 3704 loose reverse path filter)
net.ipv4.conf.all.rp_filter = 2
net.ipv4.conf.default.rp_filter = 2
SYSCTL_EOF
  chmod 0644 /etc/sysctl.d/99-aether-vpn.conf 2>/dev/null || true
  for f in /proc/sys/net/ipv4/conf/*/rp_filter; do
    [ -w "$f" ] && printf '2' > "$f" 2>/dev/null || true
  done
fi

# Allow active local desktop sessions to manage per-link systemd-resolved DNS for TUN without prompts
if [ -d /etc/polkit-1/rules.d ]; then
  cat > /etc/polkit-1/rules.d/49-aether-resolved.rules <<'POLKIT_EOF'
polkit.addRule(function(action, subject) {
    if (
        action.id === "org.freedesktop.resolve1.set-dns-servers" ||
        action.id === "org.freedesktop.resolve1.set-domains" ||
        action.id === "org.freedesktop.resolve1.set-default-route" ||
        action.id === "org.freedesktop.resolve1.revert"
    ) {
        if (subject.local && subject.active) {
            return polkit.Result.YES;
        }
    }
});
POLKIT_EOF
  chmod 0644 /etc/polkit-1/rules.d/49-aether-resolved.rules 2>/dev/null || true
  mkdir -p /usr/local/lib/aether 2>/dev/null || true
  printf 'v1\n' > /usr/local/lib/aether/resolved-polkit.ok 2>/dev/null || true
  chmod 0644 /usr/local/lib/aether/resolved-polkit.ok 2>/dev/null || true
fi

exit 0
