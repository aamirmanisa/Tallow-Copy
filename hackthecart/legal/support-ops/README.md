# Support Inbox and Alias-Live Operational Evidence

This package tracks launch evidence for the Operational checklist items in `legal/LAUNCH_CHECKLIST.md`:

- `Customer support inbox monitored`
- `privacy@, dmca@, legal@, security@, abuse@ aliases live and routed`

It does not edit checklist state directly. It provides a strict evidence contract plus validation gates.

## Files

- `support_ops_live_evidence.schema.json` - strict JSON schema for evidence payloads
- `support_ops_live_evidence.template.json` - starter payload template
- `scripts/bootstrap_support_ops_evidence_packet.ps1` - create a dated evidence packet
- `scripts/validate_support_ops_live_evidence.ps1` - structural + launch-ready validation
- `checks/` - optional machine-readable validator outputs
- `instances/` - evidence packet instances

## Workflow

1. Bootstrap a packet:

```powershell
powershell -File hackthecart/legal/support-ops/scripts/bootstrap_support_ops_evidence_packet.ps1
```

2. Replace placeholder artifacts in the packet with real exports/logs/screenshots.
3. Run structural validation:

```powershell
powershell -File hackthecart/legal/support-ops/scripts/validate_support_ops_live_evidence.ps1
```

4. Run launch gate validation:

```powershell
powershell -File hackthecart/legal/support-ops/scripts/validate_support_ops_live_evidence.ps1 -RequireLaunchReady
```

5. Optional compliance wrapper:

```powershell
powershell -File hackthecart/infra/compliance/verify_support_ops_live.ps1 -RequireLaunchReady
```

## Status semantics

- `support_inbox_monitoring.status`: `monitored`, `degraded`, `down`
- Alias booleans:
  - `live=true` means mailbox is active and receiving
  - `routed=true` means forwarding/rules route to owned responders

`-RequireLaunchReady` fails unless:

- support inbox is `monitored`
- `queue_unacked_over_48h` is `0`
- all five required aliases are present exactly once
- all five aliases are `live=true` and `routed=true`
- required evidence file paths exist
- attestation is completed

