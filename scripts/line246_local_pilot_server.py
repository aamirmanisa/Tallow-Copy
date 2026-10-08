import json
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse, parse_qs

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        parsed = urlparse(self.path)
        qs = parse_qs(parsed.query)
        try:
            delay_ms = int(qs.get('d', ['250'])[0])
        except Exception:
            delay_ms = 250
        if delay_ms < 0:
            delay_ms = 0
        time.sleep(delay_ms / 1000.0)
        payload = {
            "ok": True,
            "path": parsed.path,
            "delay_ms": delay_ms,
            "ts": time.time(),
        }
        body = json.dumps(payload).encode('utf-8')
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, format, *args):
        return

if __name__ == '__main__':
    server = ThreadingHTTPServer(('127.0.0.1', 18765), Handler)
    server.serve_forever()
