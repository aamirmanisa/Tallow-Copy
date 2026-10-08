#!/usr/bin/env python3
"""Lightweight threaded JSON server for deterministic line246 scaling benchmarks."""

from __future__ import annotations

import argparse
import json
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="line246 local benchmark server")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=18765)
    parser.add_argument("--delay-ms", type=int, default=20)
    return parser.parse_args()


def handler_factory(delay_ms: int):
    class Handler(BaseHTTPRequestHandler):
        server_version = "line246-mock/1.0"

        def log_message(self, *_args):
            return

        def do_GET(self):
            if delay_ms > 0:
                time.sleep(delay_ms / 1000.0)

            payload = {
                "ok": True,
                "path": self.path,
                "ts": time.time(),
            }
            body = json.dumps(payload, separators=(",", ":")).encode("utf-8")

            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    return Handler


def main() -> int:
    args = parse_args()
    server = ThreadingHTTPServer((args.host, args.port), handler_factory(args.delay_ms))
    print(f"line246_mock_server listening on http://{args.host}:{args.port} delay_ms={args.delay_ms}", flush=True)
    try:
        server.serve_forever(poll_interval=0.5)
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
