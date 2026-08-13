#!/usr/bin/env python3
"""Capture the CURRENT Chrome JA4 + HTTP/2 fingerprint from a real browser.

Used by the opt-in `live-fingerprint-refresh` CI job
(.github/workflows/fingerprint-refresh-ci.yml). It launches a headless Chrome
via `--dump-dom`, fetches a JA4 oracle that reflects back the client's TLS
(JA4) and HTTP/2 fingerprint, parses the result, and writes a version-accurate
JSON snapshot to the path given by `--out`.

No third-party dependencies are required (standard library only), so it runs
on a stock GitHub `ubuntu-latest` runner. The captured JSON mirrors
`tallow::browser::http2_fingerprint::FingerprintVersionRecord` fields, so a
future `tallow fingerprint refresh` subcommand can consume it directly.

Usage:
    capture_fingerprint.py --chrome <path> --out <path> [--oracle <url>]

Exit codes:
    0  capture succeeded and wrote a snapshot
    1  Chrome/oracle unreachable or parse failed (CI will fail closed)
"""

import argparse
import json
import os
import re
import subprocess
import sys
import time


ORACLE_URL = "https://tls.peet.ws/api/all"


def find_chrome() -> str:
    for candidate in (
        os.environ.get("CHROME_BIN", ""),
        "/usr/bin/google-chrome-stable",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/usr/bin/chromium-browser",
    ):
        if candidate and os.path.exists(candidate):
            return candidate
    raise SystemExit("No Chrome/Chromium binary found. Install one before capturing.")


def run_dump_dom(chrome: str, oracle: str, timeout_s: int = 90) -> str:
    cmd = [
        chrome,
        "--headless=new",
        "--no-sandbox",
        "--disable-gpu",
        "--no-first-run",
        "--no-default-browser-check",
        "--user-data-dir=" + temp_profile_dir(),
        "--dump-dom",
        oracle,
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout_s)
    if proc.returncode != 0:
        raise RuntimeError(f"chrome exited {proc.returncode}: {proc.stderr[-800:]}")
    return proc.stdout


def temp_profile_dir() -> str:
    import tempfile
    return tempfile.mkdtemp(prefix="tallow-fp-")


def parse_body_after_html(dom: str) -> str:
    # `--dump-dom` wraps the response body in <html><head>...<body>...</body></html>.
    m = re.search(r"<body[^>]*>(.*)</body>", dom, re.DOTALL)
    return (m.group(1) if m else dom).strip()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--chrome", default=os.environ.get("CHROME_BIN", ""))
    ap.add_argument("--out", required=True, help="path for the JSON snapshot")
    ap.add_argument("--oracle", default=ORACLE_URL)
    args = ap.parse_args()

    chrome = args.chrome or find_chrome()
    print(f"[capture] chrome = {chrome}")
    print(f"[capture] oracle = {args.oracle}")

    dom = run_dump_dom(chrome, args.oracle)
    body = parse_body_after_html(dom)
    try:
        data = json.loads(body)
    except json.JSONDecodeError as e:
        print("[capture] FATAL: oracle did not return JSON; first 500 bytes:")
        print(body[:500])
        return 1

    # tls.peet.ws/api/all reflects client's own fingerprint back.
    snapshot = {
        "captured_at_epoch": int(time.time()),
        "oracle": args.oracle,
        "user_agent": data.get("user_agent", ""),
        "http_version": data.get("http_version", ""),
        "ja4": data.get("ja4", ""),
        "ja3": data.get("ja3", ""),
        "akamai_fingerprint": data.get("akamai_fingerprint", ""),
        "h2": data.get("h2", {}),
        "tls": data.get("tls", {}),
        # Cross-check against the in-tree preset baseline.
        "baseline_fingerprint_version": data.get("_tallow_version", ""),
    }

    os.makedirs(os.path.dirname(os.path.abspath(args.out)) or ".", exist_ok=True)
    with open(args.out, "w") as f:
        json.dump(snapshot, f, indent=2)
        f.write("\n")

    print("[capture] OK")
    print(f"[capture] ja4                = {snapshot['ja4']}")
    print(f"[capture] ja3                = {snapshot['ja3']}")
    print(f"[capture] akamai_fingerprint = {snapshot['akamai_fingerprint']}")
    print(f"[capture] user_agent         = {snapshot['user_agent']}")
    print(f"[capture] http_version       = {snapshot['http_version']}")
    print(f"[capture] wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
