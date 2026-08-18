#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --root-dir)
      if [[ $# -lt 2 ]]; then
        echo "[support-inbox] --root-dir requires a value" >&2
        exit 2
      fi
      ROOT_DIR="$2"
      shift 2
      ;;
    *)
      echo "[support-inbox] unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

if [[ -z "$ROOT_DIR" ]]; then
  ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
fi

LEGAL_DIR="$ROOT_DIR/hackthecart/legal"
if [[ ! -d "$LEGAL_DIR" ]]; then
  echo "[support-inbox] legal directory not found at $LEGAL_DIR" >&2
  exit 1
fi

declare -a FAILURES=()

add_failure() {
  FAILURES+=("$1")
}

check_file_exists() {
  local rel="$1"
  if [[ ! -f "$LEGAL_DIR/$rel" ]]; then
    add_failure "$rel: missing file"
    return 1
  fi
  return 0
}

assert_contains_literal() {
  local rel="$1"
  local literal="$2"
  local reason="$3"
  check_file_exists "$rel" || return 0
  if ! grep -Fq "$literal" "$LEGAL_DIR/$rel"; then
    add_failure "$rel: missing '$literal' ($reason)"
  fi
}

# Required aliases in routing.
required_aliases=(
  "support@hackthecart.app"
  "privacy@hackthecart.app"
  "dmca@hackthecart.app"
  "legal@hackthecart.app"
  "security@hackthecart.app"
  "abuse@hackthecart.app"
)

for alias in "${required_aliases[@]}"; do
  assert_contains_literal "INBOX_ROUTING.md" "$alias" "required inbox alias must be listed"
done

# Runbook structure checks.
assert_contains_literal "INBOX_ROUTING.md" "## Objective" "runbook structure check"
assert_contains_literal "INBOX_ROUTING.md" "## Required Inboxes" "runbook structure check"
assert_contains_literal "INBOX_ROUTING.md" "## Rotation" "runbook structure check"
assert_contains_literal "INBOX_ROUTING.md" "## Escalation" "runbook structure check"

assert_contains_literal "SUPPORT_INBOX_MONITORING_RUNBOOK.md" "## Objective" "runbook structure check"
assert_contains_literal "SUPPORT_INBOX_MONITORING_RUNBOOK.md" "## Daily Monitoring" "runbook structure check"
assert_contains_literal "SUPPORT_INBOX_MONITORING_RUNBOOK.md" "## Weekly Workflow Reminder" "runbook structure check"
assert_contains_literal "SUPPORT_INBOX_MONITORING_RUNBOOK.md" "## Monthly Workflow Reminder" "runbook structure check"
assert_contains_literal "SUPPORT_INBOX_MONITORING_RUNBOOK.md" "## Automation" "runbook structure check"
assert_contains_literal "SUPPORT_INBOX_MONITORING_RUNBOOK.md" "## Escalation" "runbook structure check"

assert_contains_literal "DMCA_RUNBOOK.md" "## Objective" "runbook structure check"
assert_contains_literal "DMCA_RUNBOOK.md" "## Intake" "runbook structure check"
assert_contains_literal "DMCA_RUNBOOK.md" "## Validation" "runbook structure check"
assert_contains_literal "DMCA_RUNBOOK.md" "## Action" "runbook structure check"
assert_contains_literal "DMCA_RUNBOOK.md" "## Counter-Notice" "runbook structure check"
assert_contains_literal "DMCA_RUNBOOK.md" "## SLA Targets" "runbook structure check"
assert_contains_literal "DMCA_RUNBOOK.md" "## Staffing" "runbook structure check"
assert_contains_literal "DMCA_RUNBOOK.md" "## Evidence Retention" "runbook structure check"

assert_contains_literal "CEASE_AND_DESIST_RUNBOOK.md" "## Objective" "runbook structure check"
assert_contains_literal "CEASE_AND_DESIST_RUNBOOK.md" "## Intake" "runbook structure check"
assert_contains_literal "CEASE_AND_DESIST_RUNBOOK.md" "## Triage" "runbook structure check"
assert_contains_literal "CEASE_AND_DESIST_RUNBOOK.md" "## Containment" "runbook structure check"
assert_contains_literal "CEASE_AND_DESIST_RUNBOOK.md" "## Decision" "runbook structure check"
assert_contains_literal "CEASE_AND_DESIST_RUNBOOK.md" "## SLA Targets" "runbook structure check"
assert_contains_literal "CEASE_AND_DESIST_RUNBOOK.md" "## Ownership" "runbook structure check"

assert_contains_literal "MAP_TAKEDOWN_RUNBOOK.md" "## Purpose" "runbook structure check"
assert_contains_literal "MAP_TAKEDOWN_RUNBOOK.md" "## Intake" "runbook structure check"
assert_contains_literal "MAP_TAKEDOWN_RUNBOOK.md" "## Review" "runbook structure check"
assert_contains_literal "MAP_TAKEDOWN_RUNBOOK.md" "## Action" "runbook structure check"
assert_contains_literal "MAP_TAKEDOWN_RUNBOOK.md" "## Audit" "runbook structure check"
assert_contains_literal "MAP_TAKEDOWN_RUNBOOK.md" "## Staffing" "runbook structure check"

assert_contains_literal "SECURITY_ONCALL_ROTATION.md" "## Rotation Model" "runbook structure check"
assert_contains_literal "SECURITY_ONCALL_ROTATION.md" "## Coverage" "runbook structure check"
assert_contains_literal "SECURITY_ONCALL_ROTATION.md" "## Responsibilities" "runbook structure check"
assert_contains_literal "SECURITY_ONCALL_ROTATION.md" "## Handoffs" "runbook structure check"

# Alias coverage across owning docs.
assert_contains_literal "INBOX_ROUTING.md" "support@hackthecart.app" "alias coverage check"
assert_contains_literal "DMCA_RUNBOOK.md" "support@hackthecart.app" "alias coverage check"
assert_contains_literal "SUPPORT_INBOX_MONITORING_RUNBOOK.md" "support@hackthecart.app" "alias coverage check"

assert_contains_literal "INBOX_ROUTING.md" "privacy@hackthecart.app" "alias coverage check"
assert_contains_literal "PRIVACY_POLICY.md" "privacy@hackthecart.app" "alias coverage check"
assert_contains_literal "SUPPORT_INBOX_MONITORING_RUNBOOK.md" "privacy@hackthecart.app" "alias coverage check"

assert_contains_literal "INBOX_ROUTING.md" "dmca@hackthecart.app" "alias coverage check"
assert_contains_literal "DMCA_RUNBOOK.md" "dmca@hackthecart.app" "alias coverage check"

assert_contains_literal "INBOX_ROUTING.md" "legal@hackthecart.app" "alias coverage check"
assert_contains_literal "CEASE_AND_DESIST_RUNBOOK.md" "legal@hackthecart.app" "alias coverage check"
assert_contains_literal "MAP_TAKEDOWN_RUNBOOK.md" "legal@hackthecart.app" "alias coverage check"

assert_contains_literal "INBOX_ROUTING.md" "security@hackthecart.app" "alias coverage check"
assert_contains_literal "SECURITY_ONCALL_ROTATION.md" "security@hackthecart.app" "alias coverage check"
assert_contains_literal "SUPPORT_INBOX_MONITORING_RUNBOOK.md" "security@hackthecart.app" "alias coverage check"

assert_contains_literal "INBOX_ROUTING.md" "abuse@hackthecart.app" "alias coverage check"
assert_contains_literal "MAP_TAKEDOWN_RUNBOOK.md" "abuse@hackthecart.app" "alias coverage check"
assert_contains_literal "ACCEPTABLE_USE.md" "abuse@hackthecart.app" "alias coverage check"

# Routing monitoring commitments.
assert_contains_literal "INBOX_ROUTING.md" "08:00-20:00 America/Chicago" "primary response window"
assert_contains_literal "INBOX_ROUTING.md" "48 hours" "acknowledgement SLA"

# Domain drift check in operational runbooks.
domain_drift_files=(
  "INBOX_ROUTING.md"
  "SUPPORT_INBOX_MONITORING_RUNBOOK.md"
  "DMCA_RUNBOOK.md"
  "CEASE_AND_DESIST_RUNBOOK.md"
  "MAP_TAKEDOWN_RUNBOOK.md"
  "SECURITY_ONCALL_ROTATION.md"
)

for rel in "${domain_drift_files[@]}"; do
  if check_file_exists "$rel"; then
    if grep -En "@hackthecart\\.com" "$LEGAL_DIR/$rel" >/dev/null; then
      add_failure "$rel: contains @hackthecart.com (expected @hackthecart.app aliases)"
    fi
  fi
done

if [[ ${#FAILURES[@]} -gt 0 ]]; then
  echo "[support-inbox] failed: ${#FAILURES[@]} issue(s)"
  for failure in "${FAILURES[@]}"; do
    echo " - $failure"
  done
  exit 1
fi

echo "[support-inbox] OK: alias routing + runbook monitoring checks passed"
