#!/usr/bin/env bash
# Disable Tallow Tor-only egress hardening (restore normal direct egress).
set -euo pipefail
echo "[*] Flushing OUTPUT chain to restore normal egress."
iptables -F OUTPUT
iptables -S OUTPUT
echo "[*] Restored. Direct internet egress is enabled again."
echo "[*] Backup was at /tmp/egress_backup.txt (pre-hardening rules):"
cat /tmp/egress_backup.txt 2>/dev/null || true
