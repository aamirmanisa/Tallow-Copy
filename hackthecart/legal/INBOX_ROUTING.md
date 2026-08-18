# Inbox Routing and Monitoring

## Objective
Ensure regulatory and customer-facing inboxes are continuously monitored with clear ownership.

## Required Inboxes
- `support@hackthecart.app` - customer support and billing issues
- `privacy@hackthecart.app` - DSAR and privacy requests
- `dmca@hackthecart.app` - copyright notices
- `legal@hackthecart.app` - legal requests and MAP issues
- `security@hackthecart.app` - vulnerability disclosure
- `abuse@hackthecart.app` - abuse and scraping complaints

## Rotation
- Primary responder window: 08:00-20:00 America/Chicago, 7 days/week
- Weekend/holiday backup: security on-call secondary
- SLA: acknowledge all inbound requests within 48 hours

## Escalation
1. If request has legal/regulatory risk, escalate to `legal@hackthecart.app`.
2. If request has security risk, escalate to `security@hackthecart.app`.
3. If request concerns user data rights, escalate to `privacy@hackthecart.app`.

## Automation
- Runbook verifier (PowerShell): `pwsh -File hackthecart/infra/compliance/verify_support_inbox_monitoring.ps1`
- Runbook verifier (bash): `bash hackthecart/infra/compliance/verify_support_inbox_monitoring.sh`
- Scheduled reminder: `hackthecart/infra/systemd/support-inbox-monitor.timer`
