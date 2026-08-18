# Cease-and-Desist Response Runbook

## Objective
Provide a controlled legal/technical response path for C&D notices.

## Intake
1. Receive request at `legal@hackthecart.app`.
2. Assign case id and classify source, jurisdiction, and requested remedy.
3. Freeze related operational changes until triage completes.

## Triage
1. Confirm sender authority and scope.
2. Identify affected domains, routes, scrapers, or datasets.
3. Assess immediate legal risk with counsel.

## Containment
1. Apply temporary rate reductions or disable specific target integrations when required.
2. Preserve logs/evidence for disputed interactions.
3. Document every mitigation with timestamp and approver.

## Decision
1. Respond with one of: comply, partial comply, dispute, request clarification.
2. Track deadlines in the case record.
3. Publish internal postmortem after closure.

## SLA Targets
- Acknowledge inbound notices within 48 hours.
- Complete legal + engineering triage within 1 business day of acknowledgement.

## Ownership
- Legal lead: `legal@hackthecart.app`
- Engineering owner: API/platform lead
- Incident commander: assigned per case
