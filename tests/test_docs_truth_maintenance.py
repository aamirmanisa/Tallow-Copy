#!/usr/bin/env python3
"""P2-009 docs-truth maintenance regressions."""
from __future__ import annotations

import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TRUTH_LABELED_DOCS = [
    "docs/mega/tallow-1000x-blocker-register.md",
    "docs/mega/tallow-1000x-capability-matrix.md",
    "docs/mega/tallow-1000x-docs-contract-map.md",
    "docs/tallow-scraper-full-task-list.md",
    "docs/operations/tallow-request-plan-runner.md",
    "docs/operations/compliance-gate.md",
    "docs/benchmarks/benchmark-protocol.md",
]
REQUIRED_NON_CLAIMS = [
    "live scraping",
    "production browser fallback",
    "real vault",
    "destructive retention",
    "paid/live benchmark",
    "Windows support",
]


class DocsTruthMaintenanceTests(unittest.TestCase):
    def read(self, rel: str) -> str:
        return (ROOT / rel).read_text(encoding="utf-8")

    def test_high_risk_docs_have_visible_truth_labels(self) -> None:
        for rel in TRUTH_LABELED_DOCS:
            with self.subTest(path=rel):
                first_lines = "\n".join(self.read(rel).splitlines()[:8])
                self.assertIn("Docs truth label:", first_lines)

    def test_current_contract_docs_reflect_p2_008_error_object(self) -> None:
        capability = self.read("docs/mega/tallow-1000x-capability-matrix.md")
        blocker = self.read("docs/mega/tallow-1000x-blocker-register.md")
        contract_map = self.read("docs/mega/tallow-1000x-docs-contract-map.md")
        runner = self.read("docs/operations/tallow-request-plan-runner.md")

        self.assertIn("P2-008 canonical emitted error object", capability)
        self.assertIn("P2-008 canonical emitted error object", blocker)
        self.assertIn("tallow.error_object.v1", contract_map)
        self.assertIn("canonical error object", runner)
        self.assertNotIn(
            "Current rows/scripts still use legacy category names outside the Phase 5 local/mock row validator",
            contract_map,
        )

    def test_truth_docs_preserve_required_non_claims(self) -> None:
        combined = "\n".join(
            self.read(rel)
            for rel in [
                "docs/mega/tallow-1000x-blocker-register.md",
                "docs/mega/tallow-1000x-capability-matrix.md",
                "docs/mega/tallow-1000x-docs-contract-map.md",
            ]
        ).lower()
        for phrase in REQUIRED_NON_CLAIMS:
            with self.subTest(phrase=phrase):
                self.assertIn(phrase.lower(), combined)


if __name__ == "__main__":
    unittest.main()
