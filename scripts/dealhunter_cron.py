#!/usr/bin/env python3
"""Tallow Deal Hunter — automated deal monitoring cron script.

Runs every tick, scrapes configured retailers, detects price errors,
and reports findings. Designed for Hermes cron with no_agent=False.

Output: new deals and alerts as JSON to stdout.
"""
import subprocess, json, sys, os
from datetime import datetime

NIXE_DIR = "/mnt/Personal/Nixe"

def run_test(test_name):
    """Run a specific Tallow integration test and capture output."""
    result = subprocess.run(
        ["cargo", "test", "--test", "deals_integration", test_name, "--", "--nocapture"],
        cwd=NIXE_DIR,
        capture_output=True,
        text=True,
        timeout=120
    )
    return result

def main():
    print(f"## Tallow Deal Hunter — {datetime.utcnow().isoformat()}Z")
    print()

    # Step 1: Run the E2E pipeline
    print("Running E2E deal pipeline...")
    result = run_test("e2e_dealhunter_pipeline")
    
    if result.returncode != 0:
        print("❌ Pipeline failed:")
        # Extract just the error
        for line in result.stderr.split('\n'):
            if 'panicked' in line or 'FAILED' in line or 'error' in line.lower():
                print(f"  {line.strip()}")
        return

    # Step 2: Check price history stats
    print()
    print("Price history summary:")
    hist_dir = f"{NIXE_DIR}/artifacts/deals/price_history"
    if os.path.isdir(hist_dir):
        files = [f for f in os.listdir(hist_dir) if f.endswith('.jsonl')]
        for f in files:
            path = os.path.join(hist_dir, f)
            with open(path) as fh:
                lines = [l for l in fh if l.strip()]
            if lines:
                last = json.loads(lines[-1])
                retailer, sku = f.replace('.jsonl', '').split('_', 1)
                print(f"  {retailer}/{sku[:50]}: ${last.get('p', '?')} ({len(lines)} data points)")

    # Step 3: Report any critical findings
    print()
    for line in result.stdout.split('\n'):
        if 'true' in line and ('0.5' in line or '1' in line):
            print(f"🚨 Alert: {line}")

    print()
    print("✓ Deal scan complete")

if __name__ == "__main__":
    main()
