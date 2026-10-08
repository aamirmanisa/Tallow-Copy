#!/usr/bin/env python3
"""Validate checklist line 270 evidence: expand to 2,000 after KPI pass.

Linux path correction 2026-09-05 (C6 docs/scripts wave): the Windows-era
E:\\Nixe drive-root defaults below were replaced with the Linux repo root
/mnt/Personal/Nixe so the validator is runnable on the Linux/CachyOS target.
"""

from __future__ import annotations

import argparse
import csv
import json
from dataclasses import dataclass
from datetime import UTC, datetime
from pathlib import Path
from typing import Any


LINE_KEY = "8.expand_to_2000_after_kpi_pass"
DEFAULT_KPI_JSON = Path(r"/mnt/Personal/Nixe/docs/mega/pilot_domain_class_kpi_dashboard_latest.json")
DEFAULT_PHASE8_JSON = Path(r"/mnt/Personal/Nixe/artifacts/phase8_evidence/phase8_expansion_evidence_latest.json")
DEFAULT_EXPANSION_CSV = Path(r"/mnt/Personal/Nixe/artifacts/phase8_evidence/expansion_domains_2000.csv")
DEFAULT_EXPANSION_EXECUTION_JSON = Path(r"/mnt/Personal/Nixe/artifacts/expansion/run_2000.json")
DEFAULT_OUTPUT_DIR = Path(r"/mnt/Personal/Nixe/artifacts/phase8_evidence")


@dataclass
class JsonLoadResult:
    exists: bool
    data: dict[str, Any] | None
    error: str | None


def utc_now() -> datetime:
    return datetime.now(UTC)


def isoformat_utc(dt: datetime) -> str:
    return dt.astimezone(UTC).isoformat().replace("+00:00", "Z")


def parse_iso_datetime(value: Any) -> datetime | None:
    if not isinstance(value, str) or not value.strip():
        return None
    text = value.strip()
    if text.endswith("Z"):
        text = text[:-1] + "+00:00"
    try:
        return datetime.fromisoformat(text)
    except ValueError:
        return None


def path_info(path: Path) -> dict[str, Any]:
    if not path.exists():
        return {"path": str(path), "exists": False}
    stat = path.stat()
    return {
        "path": str(path),
        "exists": True,
        "size_bytes": stat.st_size,
        "modified_at_utc": isoformat_utc(datetime.fromtimestamp(stat.st_mtime, UTC)),
    }


def load_json(path: Path) -> JsonLoadResult:
    if not path.exists():
        return JsonLoadResult(exists=False, data=None, error=None)
    try:
        with path.open("r", encoding="utf-8-sig") as f:
            data = json.load(f)
        if not isinstance(data, dict):
            return JsonLoadResult(exists=True, data=None, error="JSON root is not an object")
        return JsonLoadResult(exists=True, data=data, error=None)
    except Exception as exc:  # noqa: BLE001
        return JsonLoadResult(exists=True, data=None, error=str(exc))


def get_check_pass(checks: list[Any], name: str) -> bool | None:
    for check in checks:
        if isinstance(check, dict) and check.get("name") == name:
            passed = check.get("passed")
            if isinstance(passed, bool):
                return passed
            return None
    return None


def summarize_expansion_csv(path: Path) -> dict[str, Any]:
    summary: dict[str, Any] = path_info(path)
    summary.update(
        {
            "row_count": 0,
            "unique_domain_count": 0,
            "duplicate_domain_count": 0,
            "headers": [],
            "sample_domains": [],
            "error": None,
        }
    )
    if not summary["exists"]:
        return summary
    try:
        domains: list[str] = []
        with path.open("r", encoding="utf-8-sig", newline="") as f:
            reader = csv.DictReader(f)
            headers = reader.fieldnames or []
            summary["headers"] = headers
            for row in reader:
                domain = (row.get("domain") or "").strip().lower()
                if domain:
                    domains.append(domain)
        unique_domains = set(domains)
        summary["row_count"] = len(domains)
        summary["unique_domain_count"] = len(unique_domains)
        summary["duplicate_domain_count"] = len(domains) - len(unique_domains)
        summary["sample_domains"] = domains[:10]
        return summary
    except Exception as exc:  # noqa: BLE001
        summary["error"] = str(exc)
        return summary


def find_phase8_line(phase8_doc: dict[str, Any] | None, line_key: str) -> dict[str, Any] | None:
    if not phase8_doc:
        return None
    line_results = phase8_doc.get("line_results")
    if not isinstance(line_results, list):
        return None
    for item in line_results:
        if isinstance(item, dict) and item.get("line_key") == line_key:
            return item
    return None


def choose_execution_timestamp(execution_doc: dict[str, Any]) -> datetime | None:
    for key in (
        "generated_at_utc",
        "completed_at_utc",
        "finished_at_utc",
        "run_finished_at_utc",
        "created_at_utc",
    ):
        dt = parse_iso_datetime(execution_doc.get(key))
        if dt is not None:
            return dt
    return None


def render_markdown(report: dict[str, Any]) -> str:
    kpi = report["kpi_prerequisite"]
    cohort = report["expansion_2000_cohort_csv"]
    exec_ev = report["expansion_2000_execution_evidence"]
    reasons = report["line270_gate"]["fail_reasons"]
    lines: list[str] = []
    lines.append("# Line 270 Expansion-to-2000 Validation")
    lines.append("")
    lines.append(f"- Generated at: {report['generated_at_utc']}")
    lines.append("- Checklist line: `270`")
    lines.append("- Line text: `Expand to 2,000 after KPI pass.`")
    lines.append(f"- Verdict: `{report['line270_gate']['verdict']}`")
    lines.append("")
    lines.append("## KPI Prerequisite State")
    lines.append(f"- KPI dashboard exists: `{kpi['dashboard_file']['exists']}`")
    lines.append(f"- KPI overall_status: `{kpi['overall_status']}`")
    lines.append(f"- KPI pass flags satisfied: `{kpi['kpi_prereq_pass']}`")
    lines.append(f"- T1/T2 share: `{kpi['t1_t2_share']}` (threshold `{kpi['t1_t2_threshold']}`)")
    lines.append(f"- T1/T2 threshold pass: `{kpi['t1_t2_threshold_pass']}`")
    lines.append(f"- Completeness no loss: `{kpi['completeness_no_loss']}`")
    lines.append("")
    lines.append("## expansion_2000 Evidence")
    lines.append(f"- Cohort CSV exists: `{cohort['exists']}`")
    lines.append(f"- Cohort row_count: `{cohort['row_count']}`")
    lines.append(f"- Cohort unique_domain_count: `{cohort['unique_domain_count']}`")
    lines.append(f"- Cohort duplicate_domain_count: `{cohort['duplicate_domain_count']}`")
    lines.append(f"- Execution evidence JSON exists: `{exec_ev['file']['exists']}`")
    lines.append(f"- Execution evidence content valid JSON: `{exec_ev['json_valid']}`")
    lines.append(f"- KPI timestamp <= execution timestamp: `{report['timing']['kpi_before_execution']}`")
    lines.append("")
    lines.append("## Phase8 Gate Snapshot")
    lines.append(f"- phase8 line status: `{report['phase8_line_snapshot']['verified_status']}`")
    lines.append(f"- phase8 line notes: `{report['phase8_line_snapshot']['notes']}`")
    lines.append("")
    lines.append("## Fail Reasons")
    if reasons:
        for reason in reasons:
            lines.append(f"- {reason}")
    else:
        lines.append("- None")
    lines.append("")
    lines.append("## Output Files")
    lines.append(f"- JSON latest: `{report['artifacts_written']['json_latest']}`")
    lines.append(f"- JSON timestamped: `{report['artifacts_written']['json_timestamped']}`")
    lines.append(f"- Markdown latest: `{report['artifacts_written']['markdown_latest']}`")
    lines.append(f"- Markdown timestamped: `{report['artifacts_written']['markdown_timestamped']}`")
    lines.append("")
    return "\n".join(lines)


def build_report(
    *,
    kpi_json_path: Path,
    phase8_json_path: Path,
    expansion_csv_path: Path,
    expansion_execution_json_path: Path,
    output_dir: Path,
) -> dict[str, Any]:
    now = utc_now()

    kpi_loaded = load_json(kpi_json_path)
    phase8_loaded = load_json(phase8_json_path)
    exec_loaded = load_json(expansion_execution_json_path)
    cohort_summary = summarize_expansion_csv(expansion_csv_path)

    kpi_doc = kpi_loaded.data or {}
    checks = kpi_doc.get("checks")
    checks_list = checks if isinstance(checks, list) else []

    overall_status = str(kpi_doc.get("overall_status", "")).upper()
    t1_t2_share = kpi_doc.get("kpi_dashboard", {}).get("t1_t2_share")
    t1_t2_threshold = kpi_doc.get("kpi_dashboard", {}).get("t1_t2_threshold")
    t1_t2_threshold_pass = kpi_doc.get("kpi_dashboard", {}).get("t1_t2_threshold_pass")
    completeness_no_loss = kpi_doc.get("kpi_dashboard", {}).get("completeness_no_loss")

    check_t1_t2_share = get_check_pass(checks_list, "pilot_t1_t2_share")
    check_completeness = get_check_pass(checks_list, "pilot_completeness_no_loss")

    kpi_prereq_pass = (
        kpi_loaded.exists
        and kpi_loaded.error is None
        and overall_status == "PASS"
        and t1_t2_threshold_pass is True
        and completeness_no_loss is True
        and check_t1_t2_share is True
        and check_completeness is True
    )

    execution_doc = exec_loaded.data or {}
    execution_timestamp = choose_execution_timestamp(execution_doc) if execution_doc else None
    kpi_timestamp = parse_iso_datetime(kpi_doc.get("generated_at_utc"))
    kpi_before_execution = (
        (kpi_timestamp is not None)
        and (execution_timestamp is not None)
        and (kpi_timestamp <= execution_timestamp)
    )

    phase8_line = find_phase8_line(phase8_loaded.data, LINE_KEY)
    phase8_status = ""
    phase8_notes = ""
    if phase8_line:
        phase8_status = str(phase8_line.get("verified_status", ""))
        phase8_notes = str(phase8_line.get("notes", ""))

    cohort_is_valid = (
        bool(cohort_summary["exists"])
        and cohort_summary["error"] is None
        and int(cohort_summary["row_count"]) >= 2000
    )
    execution_exists = bool(exec_loaded.exists)
    execution_valid = execution_exists and exec_loaded.error is None and exec_loaded.data is not None

    fail_reasons: list[str] = []
    if not kpi_prereq_pass:
        fail_reasons.append("KPI prerequisite check did not fully pass.")
    if not cohort_is_valid:
        fail_reasons.append("expansion_domains_2000.csv missing or row_count < 2000.")
    if not execution_exists:
        fail_reasons.append("run_2000.json execution evidence is missing.")
    elif not execution_valid:
        fail_reasons.append("run_2000.json exists but could not be parsed as JSON.")
    if execution_exists and execution_valid and not kpi_before_execution:
        fail_reasons.append("Execution evidence timestamp does not prove KPI-pass-before-expansion ordering.")
    if phase8_status and phase8_status != "verified_true":
        fail_reasons.append(f"phase8 line status is `{phase8_status}` (not `verified_true`).")

    verdict = "PASS" if not fail_reasons else "FAIL"

    ts_slug = now.strftime("%Y%m%d-%H%M%SZ")
    json_timestamped = output_dir / f"line270_expansion_2000_validation_{ts_slug}.json"
    json_latest = output_dir / "line270_expansion_2000_validation_latest.json"
    md_timestamped = output_dir / f"line270_expansion_2000_validation_{ts_slug}.md"
    md_latest = output_dir / "line270_expansion_2000_validation_latest.md"

    report: dict[str, Any] = {
        "schema_version": "line270.expansion_2000.validation.v1",
        "generated_at_utc": isoformat_utc(now),
        "checklist_line": 270,
        "checklist_text": "Expand to 2,000 after KPI pass.",
        "line_key": LINE_KEY,
        "inputs": {
            "kpi_dashboard_json": str(kpi_json_path),
            "phase8_expansion_evidence_json": str(phase8_json_path),
            "expansion_2000_csv": str(expansion_csv_path),
            "expansion_2000_execution_json": str(expansion_execution_json_path),
        },
        "kpi_prerequisite": {
            "dashboard_file": path_info(kpi_json_path),
            "json_valid": kpi_loaded.error is None and kpi_loaded.data is not None,
            "json_error": kpi_loaded.error,
            "overall_status": overall_status or None,
            "t1_t2_share": t1_t2_share,
            "t1_t2_threshold": t1_t2_threshold,
            "t1_t2_threshold_pass": t1_t2_threshold_pass,
            "completeness_no_loss": completeness_no_loss,
            "check_pilot_t1_t2_share_passed": check_t1_t2_share,
            "check_pilot_completeness_no_loss_passed": check_completeness,
            "kpi_generated_at_utc": kpi_doc.get("generated_at_utc"),
            "kpi_prereq_pass": kpi_prereq_pass,
        },
        "expansion_2000_cohort_csv": cohort_summary,
        "expansion_2000_execution_evidence": {
            "file": path_info(expansion_execution_json_path),
            "json_valid": exec_loaded.error is None and exec_loaded.data is not None,
            "json_error": exec_loaded.error,
            "generated_at_utc": execution_doc.get("generated_at_utc"),
            "top_level_keys": sorted(execution_doc.keys()) if execution_doc else [],
        },
        "timing": {
            "kpi_timestamp_utc": isoformat_utc(kpi_timestamp) if kpi_timestamp else None,
            "execution_timestamp_utc": isoformat_utc(execution_timestamp) if execution_timestamp else None,
            "kpi_before_execution": kpi_before_execution,
        },
        "phase8_line_snapshot": {
            "phase8_file": path_info(phase8_json_path),
            "json_valid": phase8_loaded.error is None and phase8_loaded.data is not None,
            "json_error": phase8_loaded.error,
            "verified_status": phase8_status or None,
            "notes": phase8_notes or None,
        },
        "line270_gate": {
            "verdict": verdict,
            "pass": verdict == "PASS",
            "fail_reasons": fail_reasons,
        },
        "artifacts_written": {
            "json_timestamped": str(json_timestamped),
            "json_latest": str(json_latest),
            "markdown_timestamped": str(md_timestamped),
            "markdown_latest": str(md_latest),
        },
    }
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description="Validate line 270 expansion-to-2000 evidence.")
    parser.add_argument("--kpi-json", type=Path, default=DEFAULT_KPI_JSON)
    parser.add_argument("--phase8-json", type=Path, default=DEFAULT_PHASE8_JSON)
    parser.add_argument("--expansion-csv", type=Path, default=DEFAULT_EXPANSION_CSV)
    parser.add_argument("--expansion-execution-json", type=Path, default=DEFAULT_EXPANSION_EXECUTION_JSON)
    parser.add_argument("--output-dir", type=Path, default=DEFAULT_OUTPUT_DIR)
    args = parser.parse_args()

    output_dir: Path = args.output_dir
    output_dir.mkdir(parents=True, exist_ok=True)

    report = build_report(
        kpi_json_path=args.kpi_json,
        phase8_json_path=args.phase8_json,
        expansion_csv_path=args.expansion_csv,
        expansion_execution_json_path=args.expansion_execution_json,
        output_dir=output_dir,
    )

    json_timestamped = Path(report["artifacts_written"]["json_timestamped"])
    json_latest = Path(report["artifacts_written"]["json_latest"])
    md_timestamped = Path(report["artifacts_written"]["markdown_timestamped"])
    md_latest = Path(report["artifacts_written"]["markdown_latest"])

    json_text = json.dumps(report, indent=2)
    markdown_text = render_markdown(report)

    json_timestamped.write_text(json_text + "\n", encoding="utf-8")
    json_latest.write_text(json_text + "\n", encoding="utf-8")
    md_timestamped.write_text(markdown_text + "\n", encoding="utf-8")
    md_latest.write_text(markdown_text + "\n", encoding="utf-8")

    print(f"WROTE {json_timestamped}")
    print(f"WROTE {json_latest}")
    print(f"WROTE {md_timestamped}")
    print(f"WROTE {md_latest}")
    print(f"LINE270_VERDICT {report['line270_gate']['verdict']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
