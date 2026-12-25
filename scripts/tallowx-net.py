#!/usr/bin/env python3
"""tallowx network transport helper.

The Tallow engine exposes no working socket/QUIC primitive yet
(docs/ENGINE-FINDINGS.md finding 19), so the wire leg lives here, in the
repo, until it does. Everything above the wire -- manifest negotiation,
delta selection, pack format, verification -- is tallowx.tl; this helper
only moves bytes:

  serve   PORT MANIFEST_FILE OUT_PACK   accept one connection, send the
                                        manifest (length-prefixed), then
                                        receive a pack stream to OUT_PACK
  connect HOST PORT MANIFEST_OUT PACK   connect, receive the peer manifest
                                        to MANIFEST_OUT, then send PACK

One connection, then exit. No encryption: this is a LAN-direct transport,
the same trust shape as LocalSend with encryption off. Do not expose the
port to untrusted networks.
"""
import socket
import struct
import sys

CHUNK = 1024 * 1024


def send_all(conn, data):
    conn.sendall(data)


def recv_exact(conn, n):
    buf = b""
    while len(buf) < n:
        part = conn.recv(min(CHUNK, n - len(buf)))
        if not part:
            raise ConnectionError("peer closed early")
        buf += part
    return buf


def serve(port, manifest_path, out_pack):
    with open(manifest_path, "rb") as f:
        manifest = f.read()
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(("0.0.0.0", port))
    srv.listen(1)
    print(f"listening on port {port}", flush=True)
    conn, addr = srv.accept()
    print(f"connection from {addr[0]}", flush=True)
    with conn:
        send_all(conn, struct.pack(">Q", len(manifest)))
        send_all(conn, manifest)
        total = struct.unpack(">Q", recv_exact(conn, 8))[0]
        received = 0
        with open(out_pack, "wb") as out:
            while received < total:
                part = conn.recv(min(CHUNK, total - received))
                if not part:
                    raise ConnectionError("peer closed early")
                out.write(part)
                received += len(part)
    srv.close()
    print(f"received {received} bytes", flush=True)


def connect(host, port, manifest_out, pack_path):
    # The pack is built by tallowx.tl after it sees the peer manifest
    # (delta selection), so wait for the .ready marker before sending.
    import os
    import time

    conn = socket.create_connection((host, port), timeout=30)
    with conn:
        mlen = struct.unpack(">Q", recv_exact(conn, 8))[0]
        manifest = recv_exact(conn, mlen) if mlen else b""
        with open(manifest_out, "wb") as f:
            f.write(manifest)
        ready = pack_path + ".ready"
        deadline = time.time() + 600
        while not os.path.exists(ready):
            if time.time() > deadline:
                raise TimeoutError("pack was never built")
            time.sleep(0.05)
        with open(pack_path, "rb") as f:
            pack = f.read()
        send_all(conn, struct.pack(">Q", len(pack)))
        send_all(conn, pack)
    print(f"sent {len(pack)} bytes", flush=True)


def main(argv):
    if len(argv) == 5 and argv[1] == "serve":
        serve(int(argv[2]), argv[3], argv[4])
    elif len(argv) == 6 and argv[1] == "connect":
        connect(argv[2], int(argv[3]), argv[4], argv[5])
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
