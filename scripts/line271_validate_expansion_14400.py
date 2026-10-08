#!/usr/bin/env python3
"""Validate checklist line 271 evidence: expand to 14,400+ after stability window.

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


LINE_KEY = "8.expand_to_14400_after_stability_window"
LINE270_KEY = "8.expand_to_2000_after_kpi_pass"
DEFAULT_KPI_JSON = Path(r"/mnt/Personal/Nixe/docs/mega/pilot_domain_class_kpi_dashboard_latest.json")
DEFAULT_PHASE8_JSON = Path(r"/mnt/Personal/Nixe/artifacts/phase8_evidence/phase8_expansion_evidence_latest.json")
DEFAULT_LINE270_VALIDATION_JSON = Path(
    r"/mnt/Personal/Nixe/artifacts/phase8_evidence/line270_expansion_2000_validation_latest.json"
)
DEFAULT_EXPANSION_CSV = Path(r"/mnt/Personal/Nixe/artifacts/phase8_evidence/expansion_domains_14400.csv")
DEFAULT_EXPANSION_EXECUTION_JSON = Path(r"/mnt/Personal/Nixe/artifacts/expansion/run_14400.json")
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


def get_nested_value(doc: Any, keys: list[str]) -> Any:
    current = doc
    for key in keys:
        if not isinstance(current, dict) or key not in current:
            return None
        current = current[key]
    return current


def parse_bool(value: Any) -> bool | None:
    if isinstance(value, bool):
        return value
    if isinstance(value, str):
        normalized = value.strip().lower()
        if normalized in {"true", "yes", "1"}:
            return True
        if normalized in {"false", "no", "0"}:
            return False
    return None


def parse_int(value: Any) -> int | None:
    if isinstance(value, bool):
        return None
    if isinstance(value, int):
        return value
    if isinstance(value, float):
        return int(value)
    if isinstance(value, str) and value.strip():
        try:
            return int(value.strip())
        except ValueError:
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


def resolve_stability_window(
    phase8_doc: dict[str, Any] | None,
    kpi_doc: dict[str, Any] | None,
    execution_doc: dict[str, Any] | None,
) -> dict[str, Any]:
    phase8_slos = phase8_doc.get("slos") if isinstance(phase8_doc, dict) else {}
    phase8_stability = parse_bool(get_nested_value(phase8_doc, ["slos", "stability_window_met"]))
    kpi_stability = parse_bool(get_nested_value(kpi_doc, ["summary", "stability_window_met"]))
    exec_stability = parse_bool(get_nested_value(execution_doc, ["summary", "stability_window_met"]))
    if exec_stability is None:
        exec_stability = parse_bool(get_nested_value(execution_doc, ["stability_window_met"]))

    phase8_days = parse_int(get_nested_value(phase8_doc, ["slos", "stability_window_days"]))
    kpi_days = parse_int(get_nested_value(kpi_doc, ["summary", "stability_window_days"]))
    exec_days = parse_int(get_nested_value(execution_doc, ["summary", "stability_window_days"]))
    if exec_days is None:
        exec_days = parse_int(get_nested_value(execution_doc, ["stability_window_days"]))
    days = phase8_days if phase8_days is not None else kpi_days if kpi_days is not None else exec_days

    resolved_value: bool | None = None
    resolved_source = None
    for source, value in (
        ("phase8.slos.stability_window_met", phase8_stability),
        ("kpi.summary.stability_window_met", kpi_stability),
        ("run_14400.summary.stability_window_met", exec_stability),
    ):
        if value is not None:
            resolved_value = value
            resolved_source = source
            break

    return {
        "window_days": days,
        "phase8_value": phase8_stability,
        "kpi_value": kpi_stability,
        "execution_value": exec_stability,
        "resolved_value": resolved_value,
        "resolved_source": resolved_source,
        "pass": resolved_value is True,
        "phase8_slos_present": isinstance(phase8_slos, dict),
    }


def render_markdown(report: dict[str, Any]) -> str:
    prereq = report["prerequisite_2000_gate"]
    stability = report["stability_window"]
    cohort = report["expansion_14400_cohort_csv"]
    exec_ev = report["expansion_14400_execution_evidence"]
    reasons = report["line271_gate"]["fail_reasons"]
    lines: list[str] = []
    lines.append("# Line 271 Expansion-to-14400 Validation")
    lines.append("")
    lines.append(f"- Generated at: {report['generated_at_utc']}")
    lines.append("- Checklist line: `271`")
    lines.append("- Line text: `Expand to 14,400+ after stability window.`")
    lines.append(f"- Verdict: `{report['line271_gate']['verdict']}`")
    lines.append("")
    lines.append("## Stability Window Status")
    lines.append(f"- stability_window_status: `{'PASS' if stability['pass'] else 'FAIL'}`")
    lines.append(f"- resolved value: `{stability['resolved_value']}`")
    lines.append(f"- resolved source: `{stability['resolved_source']}`")
    lines.append(f"- configured window days: `{stability['window_days']}`")
    lines.append(f"- phase8.slos.stability_window_met: `{stability['phase8_value']}`")
    lines.append(f"- kpi.summary.stability_window_met: `{stability['kpi_value']}`")
    lines.append(f"- run_14400.summary.stability_window_met: `{stability['execution_value']}`")
    lines.append("")
    lines.append("## expansion_14400 Evidence Status")
    lines.append(f"- expansion_14400_evidence_status: `{'PASS' if exec_ev['pass'] else 'FAIL'}`")
    lines.append(f"- execution evidence JSON exists: `{exec_ev['file']['exists']}`")
    lines.append(f"- execution evidence JSON valid: `{exec_ev['json_valid']}`")
    lines.append(f"- cohort CSV exists: `{cohort['exists']}`")
    lines.append(f"- cohort row_count: `{cohort['row_count']}`")
    lines.append(f"- cohort unique_domain_count: `{cohort['unique_domain_count']}`")
    lines.append(f"- cohort duplicate_domain_count: `{cohort['duplicate_domain_count']}`")
    lines.append("")
    lines.append("## 2,000 Expansion Prerequisite")
    lines.append(f"- prereq gate status: `{'PASS' if prereq['expansion_2000_prereq_pass'] else 'FAIL'}`")
    lines.append(f"- line270 validator file exists: `{prereq['line270_validation_file']['exists']}`")
    lines.append(f"- line270 validator pass: `{prereq['line270_validation_pass']}`")
    lines.append(f"- phase8 line270 status: `{prereq['phase8_line270_verified_status']}`")
    lines.append("")
    lines.append("## Phase8 Gate Snapshot")
    lines.append(f"- phase8 line271 status: `{report['phase8_line_snapshot']['verified_status']}`")
    lines.append(f"- phase8 line271 notes: `{report['phase8_line_snapshot']['notes']}`")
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
    line270_validation_json_path: Path,
    expansion_csv_path: Path,
    expansion_execution_json_path: Path,
    output_dir: Path,
) -> dict[str, Any]:
    now = utc_now()
    phase8_loaded = load_json(phase8_json_path)
    line270_loaded = load_json(line270_validation_json_path)
    kpi_loaded = load_json(kpi_json_path)
    exec_loaded = load_json(expansion_execution_json_path)
    cohort_summary = summarize_expansion_csv(expansion_csv_path)

    phase8_doc = phase8_loaded.data or {}
    line270_doc = line270_loaded.data or {}
    kpi_doc = kpi_loaded.data or {}
    execution_doc = exec_loaded.data or {}

    line271_phase8 = find_phase8_line(phase8_doc, LINE_KEY)
    line270_phase8 = find_phase8_line(phase8_doc, LINE270_KEY)

    phase8_line271_status = str((line271_phase8 or {}).get("verified_status", "")) or None
    phase8_line271_notes = str((line271_phase8 or {}).get("notes", "")) or None
    phase8_line270_status = str((line270_phase8 or {}).get("verified_status", "")) or None
    phase8_line270_notes = str((line270_phase8 or {}).get("notes", "")) or None

    line270_validation_pass = parse_bool(get_nested_value(line270_doc, ["line270_gate", "pass"]))
    line270_validation_verdict = get_nested_value(line270_doc, ["line270_gate", "verdict"])
    prereq_pass = (line270_validation_pass is True) or (phase8_line270_status == "verified_true")

    stability = resolve_stability_window(phase8_doc, kpi_doc, execution_doc)

    execution_exists = bool(exec_loaded.exists)
    execution_valid = execution_exists and exec_loaded.error is None and exec_loaded.data is not None
    execution_evidence_pass = execution_exists and execution_valid

    cohort_is_valid = (
        bool(cohort_summary["exists"])
        and cohort_summary["error"] is None
        and int(cohort_summary["row_count"]) >= 14400
    )

    execution_timestamp = choose_execution_timestamp(execution_doc) if execution_doc else None
    kpi_timestamp = parse_iso_datetime(kpi_doc.get("generated_at_utc"))
    kpi_before_execution = (
        (kpi_timestamp is not None)
        and (execution_timestamp is not None)
        and (kpi_timestamp <= execution_timestamp)
    )

    fail_reasons: list[str] = []
    if not prereq_pass:
        fail_reasons.append(
            "2,000 expansion prerequisite is not proven pass (line270 validator/phase8 line270 not verified_true)."
        )
    if not stability["pass"]:
        if stability["resolved_value"] is False:
            fail_reasons.append("Stability window evidence explicitly indicates requirement NOT met.")
        else:
            fail_reasons.append("Stability window evidence is missing (no explicit stability_window_met=true).")
    if not cohort_is_valid:
        fail_reasons.append("expansion_domains_14400.csv missing or row_count < 14400.")
    if not execution_exists:
        fail_reasons.append("run_14400.json execution evidence is missing.")
    elif not execution_valid:
        fail_reasons.append("run_14400.json exists but could not be parsed as JSON.")
    if execution_exists and execution_valid and not kpi_before_execution:
        fail_reasons.append("Execution evidence timestamp does not prove KPI-pass-before-expansion ordering.")
    if phase8_line271_status and phase8_line271_status != "verified_true":
        fail_reasons.append(f"phase8 line status is `{phase8_line271_status}` (not `verified_true`).")

    verdict = "PASS" if not fail_reasons else "FAIL"
    ts_slug = now.strftime("%Y%m%d-%H%M%SZ")
    json_timestamped = output_dir / f"line271_expansion_14400_validation_{ts_slug}.json"
    json_latest = output_dir / "line271_expansion_14400_validation_latest.json"
    md_timestamped = output_dir / f"line271_expansion_14400_validation_{ts_slug}.md"
    md_latest = output_dir / "line271_expansion_14400_validation_latest.md"

    report: dict[str, Any] = {
        "schema_version": "line271.expansion_14400.validation.v1",
        "generated_at_utc": isoformat_utc(now),
        "checklist_line": 271,
        "checklist_text": "Expand to 14,400+ after stability window.",
        "line_key": LINE_KEY,
        "inputs": {
            "kpi_dashboard_json": str(kpi_json_path),
            "phase8_expansion_evidence_json": str(phase8_json_path),
            "line270_validation_json": str(line270_validation_json_path),
            "expansion_14400_csv": str(expansion_csv_path),
            "expansion_14400_execution_json": str(expansion_execution_json_path),
        },
        "prerequisite_2000_gate": {
            "line270_validation_file": path_info(line270_validation_json_path),
            "line270_validation_json_valid": line270_loaded.error is None and line270_loaded.data is not None,
            "line270_validation_json_error": line270_loaded.error,
            "line270_validation_verdict": line270_validation_verdict,
            "line270_validation_pass": line270_validation_pass,
            "phase8_line270_verified_status": phase8_line270_status,
            "phase8_line270_notes": phase8_line270_notes,
            "expansion_2000_prereq_pass": prereq_pass,
        },
        "stability_window": stability,
        "expansion_14400_cohort_csv": cohort_summary,
        "expansion_14400_execution_evidence": {
            "file": path_info(expansion_execution_json_path),
            "json_valid": execution_valid,
            "json_error": exec_loaded.error,
            "generated_at_utc": execution_doc.get("generated_at_utc"),
            "top_level_keys": sorted(execution_doc.keys()) if execution_doc else [],
            "pass": execution_evidence_pass,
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
            "verified_status": phase8_line271_status,
            "notes": phase8_line271_notes,
        },
        "line271_gate": {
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
    parser = argparse.ArgumentParser(description="Validate line 271 expansion-to-14400 evidence.")
    parser.add_argument("--kpi-json", type=Path, default=DEFAULT_KPI_JSON)
    parser.add_argument("--phase8-json", type=Path, default=DEFAULT_PHASE8_JSON)
    parser.add_argument("--line270-validation-json", type=Path, default=DEFAULT_LINE270_VALIDATION_JSON)
    parser.add_argument("--expansion-csv", type=Path, default=DEFAULT_EXPANSION_CSV)
    parser.add_argument("--expansion-execution-json", type=Path, default=DEFAULT_EXPANSION_EXECUTION_JSON)
    parser.add_argument("--output-dir", type=Path, default=DEFAULT_OUTPUT_DIR)
    args = parser.parse_args()

    output_dir: Path = args.output_dir
    output_dir.mkdir(parents=True, exist_ok=True)

    report = build_report(
        kpi_json_path=args.kpi_json,
        phase8_json_path=args.phase8_json,
        line270_validation_json_path=args.line270_validation_json,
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
    print(f"STABILITY_WINDOW_STATUS {'PASS' if report['stability_window']['pass'] else 'FAIL'}")
    print(
        "EXPANSION_14400_EVIDENCE_STATUS "
        f"{'PASS' if report['expansion_14400_execution_evidence']['pass'] else 'FAIL'}"
    )
    print(f"LINE271_VERDICT {report['line271_gate']['verdict']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
