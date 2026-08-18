# Support Inbox Monitoring Runbook

## Objective
Operationalize alias ownership and monitoring for inbound legal, privacy, abuse, and customer support traffic.

## Aliases in Scope
- `support@hackthecart.app`
- `privacy@hackthecart.app`
- `dmca@hackthecart.app`
- `legal@hackthecart.app`
- `security@hackthecart.app`
- `abuse@hackthecart.app`

## Daily Monitoring
1. Verify every inbox alias has an active responder for the current shift window in [INBOX_ROUTING.md](INBOX_ROUTING.md).
2. Review new inbound messages and acknowledge each request within the 48-hour SLA.
3. Route items to the owning runbook:
   - `dmca@hackthecart.app` -> [DMCA_RUNBOOK.md](DMCA_RUNBOOK.md)
   - `legal@hackthecart.app` -> [CEASE_AND_DESIST_RUNBOOK.md](CEASE_AND_DESIST_RUNBOOK.md) and [MAP_TAKEDOWN_RUNBOOK.md](MAP_TAKEDOWN_RUNBOOK.md)
   - `security@hackthecart.app` -> [SECURITY_ONCALL_ROTATION.md](SECURITY_ONCALL_ROTATION.md)
4. Escalate user data rights items from `support@hackthecart.app` to `privacy@hackthecart.app`.
5. Escalate scraping complaints to `abuse@hackthecart.app` and legal owner when policy risk exists.

## Weekly Workflow Reminder
1. Run compliance lint checks:
   - `pwsh -File hackthecart/infra/compliance/verify_support_inbox_monitoring.ps1`
   - `bash hackthecart/infra/compliance/verify_support_inbox_monitoring.sh`
2. Confirm forwarding and delegate rules still point to current on-call owners.
3. Verify mailbox credentials and MFA recovery access for `support@hackthecart.app`, `privacy@hackthecart.app`, and `security@hackthecart.app`.
4. Review unresolved messages older than 48 hours and document remediation owners.

## Monthly Workflow Reminder
1. Review rotation coverage for upcoming holidays and time-off conflicts.
2. Audit alias ownership against the active team roster.
3. Run an inbox drill with one test message per alias and confirm routing path and response ownership.
4. Store a short audit note under `legal/audit-reports/<timestamp>/inbox-monitoring.txt`.

## Automation
- Primary verifier script: `hackthecart/infra/compliance/verify_support_inbox_monitoring.ps1`
- Linux verifier script: `hackthecart/infra/compliance/verify_support_inbox_monitoring.sh`
- Scheduled reminder unit files:
  - `hackthecart/infra/systemd/support-inbox-monitor.service`
  - `hackthecart/infra/systemd/support-inbox-monitor.timer`
- Host setup command: `sudo systemctl enable --now support-inbox-monitor.timer`

## Escalation
1. If any alias is unrouted or unowned, page legal + security on-call and treat as Sev 2 operational incident.
2. If legal or regulatory deadlines are at risk, escalate immediately to `legal@hackthecart.app`.
3. If privacy/security notices are at risk, escalate immediately to `privacy@hackthecart.app` and `security@hackthecart.app`.
