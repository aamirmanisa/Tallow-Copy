#!/usr/bin/env bash
# Tallow Tor-only egress hardening (fail-closed)
# Blocks all direct (non-Tor, non-LAN) internet egress EXCEPT the Tor daemon's
# own relay connections, so no tool can accidentally leak the real IP (57.132.169.162)
# to a target (e.g. Modisoft). Reversible: run disable_tor_only_egress.sh
set -euo pipefail

TOR_UID=43            # 'tor' user
LAN="192.168.4.0/24"  # local network (NAS/router/SSH) — keep reachable

echo "[*] Backing up current OUTPUT chain to /tmp/egress_backup.txt"
iptables -S OUTPUT > /tmp/egress_backup.txt 2>/dev/null || true

echo "[*] Applying fail-closed egress rules..."
# 0. Ensure the chain starts clean
iptables -F OUTPUT

# 1. Loopback (Tor SOCKS + local services)
iptables -A OUTPUT -o lo -j ACCEPT
# 2. LAN (NAS, router, SSH, LAN services)
iptables -A OUTPUT -d "$LAN" -j ACCEPT
# 3. Established/related (return traffic to allowed outbound)
iptables -A OUTPUT -m state --state ESTABLISHED,RELATED -j ACCEPT
# 4. Tor daemon's OWN outbound (its connections to the Tor relay network)
iptables -A OUTPUT -m owner --uid-owner $TOR_UID -j ACCEPT
# 5. FAIL-CLOSED: drop all other direct internet egress
iptables -A OUTPUT -j DROP

echo "[*] OUTPUT chain now:"
iptables -S OUTPUT
echo "[*] Done. Direct (non-Tor, non-LAN) egress is now blocked."
