# Backup Policy (Production)

## Retention
- Database logical backups: retained **30 days**
- Encrypted object snapshots: retained **30 days**
- Weekly full-volume backup: retained **30 days**

This retention window matches the Privacy Policy account-deletion backup window.

## Implementation
- Backup job label: `hackthecart-prod-backup`
- Object lifecycle rule: delete objects older than 30 days
- Restore drill cadence: monthly
- CI evidence artifact: `hackthecart-restore-drill-evidence` (JSON report uploaded by workflow run)
- CI evidence report path: `/tmp/hackthecart_restore_drill_report.json`
- Backup artifact filename convention: `hackthecart_restore_drill.dump`
- Validator: `hackthecart/infra/compliance/verify_backup_restore_evidence.ps1`

## Restore Drill Checklist
1. Restore latest backup into isolated `hackthecart_restore_drill` database.
2. Validate schema and row counts for critical tables (`users`, `canonical_products`, `price_observation`).
3. Run API health checks against restored DB.
4. Validate evidence contract (JSON schema + CI naming/path convention):
   `pwsh ./hackthecart/infra/compliance/verify_backup_restore_evidence.ps1 -EvidenceReportPath /tmp/hackthecart_restore_drill_report.json`
5. Record drill result and timestamp in incident log (or retain CI artifact URL in the incident record).
