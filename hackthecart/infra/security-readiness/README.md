# Security Readiness Evidence Pack

This package captures auditable evidence for three launch checklist controls:

- `TLS 1.3 with PQC hybrid enabled`
- `Argon2id password hashing live`
- `Penetration test scheduled within 90 days of launch`

## Layout

- `templates/security_readiness_packet.template.json`: starter packet format.
- `templates/artifacts/*`: placeholder artifact examples.
- `scripts/validate_security_readiness_packet.ps1`: validator with strict mode.
- `instances/`: place real, timestamped packets and artifacts.

## Real Evidence Workflow

1. Copy the template packet into a new instance folder, for example:
   `infra/security-readiness/instances/2026-04-28/security_readiness_packet.json`
2. Replace placeholders with real values.
3. Collect real artifacts (probe output, logs, signed docs) under the same instance folder.
4. Compute artifact SHA-256 and size, then populate `sha256` and `size_bytes`.
5. Run strict validation:

```powershell
powershell -File .\hackthecart\infra\security-readiness\scripts\validate_security_readiness_packet.ps1 `
  -PacketPath hackthecart\infra\security-readiness\instances\2026-04-28\security_readiness_packet.json `
  -Strict
```

## Notes

- Strict mode fails on placeholders, missing files, hash mismatches, and control-specific failures.
- Strict mode also requires each control status to be `pass`.
- This package does not edit legal checklist files.
