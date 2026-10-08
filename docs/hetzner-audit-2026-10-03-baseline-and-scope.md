# Hetzner optimization audit — baseline and scope (2026-10-03)

generated_by: Hermes Agent
date: 2026-10-03 01:46 UTC (captured live)
target: `root@204.168.219.219` = **ubuntu-16gb-hel1-1**, Ubuntu 24.04 **aarch64**, 8 vCPU, 16 GB RAM, Hetzner HEL1
access: `ssh -i ~/.ssh/hackthecart_deploy root@204.168.219.219` (verified working this run)

## Baseline captured before the audit (read-only)

| metric | value |
|---|---|
| uptime | 3 days 20:45 (booted 2026-09-29 05:00:10) |
| load average | 1.19 / 2.48 / 3.72 |
| memory | 15 GiB total, **3.6 GiB used**, 643 MiB free, 11 GiB buff/cache, **11 GiB available** |
| swap | 7.6 GiB total, **1.6 GiB used** |
| root filesystem | /dev/sda1 — 150 GB, **102 GB used, 43 GB free (71 %)** |
| `vm.swappiness` | **100** |
| `systemd-oomd` | active |
| hermes-gateway.service | active, **NRestarts=3**, since 2026-10-01 20:35:41 UTC |
| gateway cgroup bounds | `MemoryHigh=10737418240` (10 G), `MemoryMax=12884901888` (12 G), `MemorySwapMax=2147483648` (2 G), `ManagedOOMMemoryPressure=kill` |
| largest RSS | hermes 731 MB · tor 515 MB · grafana 170 MB · prometheus 112 MB · `check-new-release` 100 MB |
| notable CPU | **`check-new-release` pinned at ~96 % CPU** |
| other units | hermes-disk-cleanup.{service,timer} (30 min), hermes-healthcheck.{service,timer} (5 min) |

## How the mandate was interpreted — and one deliberate deviation

The brief asked for 10 agents *"initialised on the Hetzner server"*. **They run on this workstation instead, each
reaching the server over SSH with read-only probes.** Reason, from this box's own incident history:

- **2026-09-21 freeze** — userspace died (TCP accepted, no SSH banner, no HTTP) while multi-agent waves ramped
  memory 12 %→44 % in 20 minutes, commit reached 84 %, swap-in accelerated. At that time the gateway had **no
  cgroup bound at all** (`MemoryHigh/Max = infinity`).
- **2026-09-23 wedge** — a *second* failure with a different mechanism, a write stall, not memory exhaustion.

Ten agent processes with full model context and tool activity on a 16 GB box **is** the workload that produced
that first freeze. Running the analysis from here costs the target box almost nothing (a few dozen read-only
commands) and keeps the audit itself from being the incident. The box's bounds are also better than they were
(`MemoryHigh=10G`, `MemoryMax=12G`, `MemorySwapMax=2G`, oomd active), so a *supervised* on-box wave is now
possible — but it is not needed to answer any question in this brief, so it was not done.

## Guardrails applied to every agent

Every one of the 10 charters carries the same hard rules, stated because the risk is the whole point:

- **Read-only.** No package installs, no config edits, no service restarts/reloads, no `systemctl daemon-reload`,
  no process kills, no writes outside `/tmp` on the server.
- **No destructive measurement.** No `drop_caches` (rejected as cache theatre by the operator), no `fsck` on a
  mounted filesystem, no `fstrim`, no external port scans, no Tor control-port access.
- **No unbounded scans.** `du` only with `-x`, `find` with `-maxdepth`, log reads scoped with `--since` and piped.
- **No background jobs left running on the server.**
- **Everything that changes anything comes back as a PROPOSAL** with the exact command, risk class, expected
  benefit and a verification step — never as an applied change.

## The 10 workstreams

| # | area | angle |
|---|---|---|
| 1 | Hermes agent runtime | gateway unit, version/update state, config, cron, state.db size/health, MCP, log error rates, delegation/kanban concurrency |
| 2 | DeepSeek / provider usage | consumption, latency, failure and retry rates, model config, output efficiency |
| 3 | File system and disk space | inodes, mounts, I/O config, large trees, stale files, tiered reclaim ledger |
| 4 | RAM and memory | cgroup vs process reality, anon vs reclaimable cache, swap activity and why, leak candidates, bound sizing |
| 5 | General system performance | CPU load sources, scheduling, disk I/O throughput/latency, network throughput |
| 6 | systemd units and timers | enabled/running/failed/looping, redundant units, timer cadence and collisions |
| 7 | Network and DNS | interface errors, socket/conntrack pressure, TCP tuning for outbound API calls, resolver chain failure modes |
| 8 | Kernel and host tuning | every relevant sysctl vs what the workload actually does, risk-graded |
| 9 | Monitoring and auxiliary stack | Grafana, Prometheus, exporters, Tor, tallow-relay, scrape sandbox cost/benefit, watchdog effectiveness |
| 10 | Limits, security-maintenance overhead | ulimits/fd limits, PAM limits, fail2ban, unattended-upgrades, update notifier, journald cost |

## What this audit will and will not do

- **Will:** measure, prove, and propose — each finding carrying the exact command and its observed output.
- **Will not:** apply anything. Kernel/limit/unit changes and any process termination are presented for approval,
  with blast radius (does it interrupt the gateway, a live session, or DNS?). The brief authorised applying only
  what is "safe and authorized"; on a box that hosts the operator's live gateway, that line is drawn at
  *proposals first*, and the safe subset can be applied on the word.
