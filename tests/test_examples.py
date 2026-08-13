#!/usr/bin/env python3
"""Release-quality example smoke tests.

These tests are local/loopback only. They do not contact public internet, read
secrets, launch a browser, or perform live scraping.
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUNNER = ROOT / "scripts" / "run_tallow_request_plan.py"
MOCK_SERVER = ROOT / "examples" / "fixtures" / "mock_server.py"
TALLOW_BIN = Path(os.environ.get("TALLOW_BIN", ROOT / "target" / "debug" / "tallow"))


class LoopbackFixture:
    def __enter__(self) -> "LoopbackFixture":
        self.proc = subprocess.Popen(
            [sys.executable, str(MOCK_SERVER), "--port", "0"],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        assert self.proc.stdout is not None
        line = self.proc.stdout.readline().strip()
        match = re.search(r"http://127\.0\.0\.1:\d+", line)
        if not match:
            self.proc.terminate()
            stderr = self.proc.stderr.read() if self.proc.stderr else ""
            raise AssertionError(f"fixture did not report URL; stdout={line!r} stderr={stderr!r}")
        self.base_url = match.group(0)
        return self

    def __exit__(self, exc_type: object, exc: object, tb: object) -> None:
        self.proc.terminate()
        try:
            self.proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait(timeout=5)
        if self.proc.stdout is not None:
            self.proc.stdout.close()
        if self.proc.stderr is not None:
            self.proc.stderr.close()


class ReleaseExamplesTests(unittest.TestCase):
    def run_plan(self, example_dir: str, base_url: str, output_dir: Path, *, expect_code: int = 0) -> dict:
        report = output_dir / "execution_report.json"
        proc = subprocess.run(
            [
                sys.executable,
                "-B",
                str(RUNNER),
                "--plan",
                str(ROOT / "examples" / example_dir / "request-plan.v1.json"),
                "--report-path",
                str(report),
                "--output-dir",
                str(output_dir),
                "--mock-base-url",
                base_url,
                "--timeout-seconds",
                "5",
            ],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
            timeout=10,
        )
        self.assertEqual(proc.returncode, expect_code, proc.stdout + proc.stderr)
        self.assertTrue(report.exists(), proc.stdout + proc.stderr)
        return json.loads(report.read_text(encoding="utf-8"))

    def test_public_source_get_batch_typechecks_without_warnings(self) -> None:
        if not TALLOW_BIN.exists():
            self.skipTest(f"missing tallow binary: {TALLOW_BIN}")
        proc = subprocess.run(
            [str(TALLOW_BIN), "check", "examples/public_source_get_batch.tl"],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
            timeout=10,
        )
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn("check passed", proc.stdout)
        self.assertIn("0 warning", proc.stdout)

    def test_request_plan_get_only_runs_against_loopback_fixture(self) -> None:
        with tempfile.TemporaryDirectory() as td, LoopbackFixture() as fixture:
            report = self.run_plan("request_plan_get_only", fixture.base_url, Path(td) / "get-only")
        self.assertTrue(report["passed"])
        self.assertEqual(report["summary"]["planned"], 2)
        self.assertEqual(report["summary"]["executed"], 2)
        self.assertEqual(report["summary"]["succeeded"], 2)
        self.assertFalse(report["non_claims"]["live_external_scraping"])
        self.assertFalse(report["non_claims"]["vault_secret_resolution"])

    def test_request_plan_post_graphql_preserves_post_body_semantics(self) -> None:
        with tempfile.TemporaryDirectory() as td, LoopbackFixture() as fixture:
            report = self.run_plan("request_plan_post_graphql", fixture.base_url, Path(td) / "post-graphql")
        self.assertTrue(report["passed"])
        self.assertEqual(report["summary"]["planned"], 1)
        self.assertEqual(report["summary"]["executed"], 1)
        self.assertEqual(report["summary"]["succeeded"], 1)
        request = report["requests"][0]
        self.assertEqual(request["method"], "POST")
        self.assertTrue(request["is_graphql"])
        self.assertEqual(request["graphql"]["operation_name"], "Products")

    def test_extraction_schema_html_writes_rows(self) -> None:
        with tempfile.TemporaryDirectory() as td, LoopbackFixture() as fixture:
            output_dir = Path(td) / "extraction"
            report = self.run_plan("extraction_schema_html", fixture.base_url, output_dir)
            rows_path = output_dir / "extraction" / "rows.jsonl"
            rows = [json.loads(line) for line in rows_path.read_text(encoding="utf-8").splitlines() if line]
        self.assertTrue(report["passed"])
        self.assertEqual(report["summary"]["extraction_rows"], 2)
        self.assertEqual(report["summary"]["extraction_quarantined"], 0)
        self.assertEqual([row["fields"]["name"]["value"] for row in rows], ["Local Mock Granola", "Fixture Coffee"])

    def test_browser_fallback_manual_gate_fails_closed_before_fetch(self) -> None:
        with tempfile.TemporaryDirectory() as td, LoopbackFixture() as fixture:
            report = self.run_plan("browser_fallback_manual_gate", fixture.base_url, Path(td) / "browser-gate", expect_code=2)
        self.assertFalse(report.get("passed", False))
        self.assertEqual(report["summary"]["executed"], 0)
        self.assertEqual(report["summary"]["blocked"], 1)
        self.assertEqual(report["summary"]["unsupported"], 1)
        self.assertEqual(report["unsupported"][0]["code"], "live_browser_fallback_not_enabled")
        self.assertFalse(report["non_claims"]["browser_execution"])

    def test_each_example_readme_contains_command_expected_output_and_non_claims(self) -> None:
        readmes = [
            ROOT / "examples" / "public_source_get_batch.README.md",
            ROOT / "examples" / "request_plan_get_only" / "README.md",
            ROOT / "examples" / "request_plan_post_graphql" / "README.md",
            ROOT / "examples" / "extraction_schema_html" / "README.md",
            ROOT / "examples" / "browser_fallback_manual_gate" / "README.md",
        ]
        for readme in readmes:
            text = readme.read_text(encoding="utf-8")
            self.assertIn("## Command", text, str(readme))
            self.assertIn("## Expected output", text, str(readme))
            self.assertIn("## Non-claims", text, str(readme))


if __name__ == "__main__":
    unittest.main()
