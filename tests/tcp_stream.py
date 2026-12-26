"""Linux-only regression for bounded-memory tallowx TCP pack sends.

Run with python3 tests/tcp_stream.py from the repository root.
The real CLI smoke test separately covers delta selection and unpacking.
"""

import hashlib
import resource
import socket
import subprocess
import tempfile
from pathlib import Path

MIB = 1024 * 1024
CAP = 64 * MIB
SIZE = 2 * CAP + 3


def limit_sender():
    resource.setrlimit(resource.RLIMIT_AS, (CAP, CAP))


def reject_oversized_manifest(helper, root, length):
    manifest = root / "rejected.manifest"
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(10)
        port = str(server.getsockname()[1])
        args = [helper, "connect", "127.0.0.1", port, manifest, root / "unused"]
        with subprocess.Popen(args, stderr=subprocess.PIPE, preexec_fn=limit_sender) as child:
            try:
                conn, _ = server.accept()
                with conn:
                    conn.sendall(length.to_bytes(8, "big"))
                    # Keep the connection open. Rejection must precede a body read.
                    _, error = child.communicate(timeout=5)
                if child.returncode != 1 or b"peer manifest exceeds 64 MiB" not in error:
                    raise RuntimeError(f"wrong rejection for {length}: {error!r}")
                if manifest.exists():
                    raise RuntimeError("published rejected manifest")
            finally:
                if child.poll() is None:
                    child.kill()


def receive_pack(helper, root, complete):
    manifest = root / "local.inventory"
    manifest.write_bytes(b"peer")
    out = root / "received.pack"
    out.write_bytes(b"previous")
    data = b"x" * (MIB + 3)
    with subprocess.Popen([helper, "serve", "0", manifest, out],
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
        try:
            port = int(child.stdout.readline().split()[-1])
            with socket.create_connection(("127.0.0.1", port), timeout=10) as conn:
                with conn.makefile("rb") as incoming:
                    if incoming.read(12) != (4).to_bytes(8, "big") + b"peer":
                        raise RuntimeError("incorrect local inventory")
                    conn.sendall((len(data) + int(not complete)).to_bytes(8, "big") + data)
                    conn.shutdown(socket.SHUT_WR)
            _, errors = child.communicate(timeout=10)
            if complete:
                if child.returncode or out.read_bytes() != data:
                    raise RuntimeError("complete pack was not published")
            elif (child.returncode != 1 or b"peer closed early" not in errors
                  or out.read_bytes() != b"previous"):
                raise RuntimeError("short transfer damaged prior pack")
            if list(root.glob("received.pack.*.part")):
                raise RuntimeError("staging file leaked")
        finally:
            if child.poll() is None:
                child.kill()


def exercise(helper, root):
    # A sparse file costs very little local storage. Mark both ends so that
    # a skipped tail or an accidental all-zero transfer cannot pass.
    pack = root / "payload"
    with pack.open("wb") as out:
        out.write(b"start")
        out.seek(SIZE - 3)
        out.write(b"end")
    with pack.open("rb") as src:
        expected = hashlib.file_digest(src, "sha256").digest()
    (root / "payload.ready").touch()
    manifest = root / "peer.manifest"
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(15)
        port = str(server.getsockname()[1])
        args = [helper, "connect", "127.0.0.1", port, manifest, pack]
        with subprocess.Popen(args, preexec_fn=limit_sender) as child:
            try:
                conn, _ = server.accept()
                with conn, conn.makefile("rb") as incoming:
                    conn.settimeout(15)
                    conn.sendall((4).to_bytes(8, "big") + b"peer")
                    if incoming.read(8) != SIZE.to_bytes(8, "big"):
                        raise RuntimeError("wrong pack length header")
                    actual = hashlib.sha256()
                    total = 0
                    while block := incoming.read(MIB):
                        total += len(block)
                        actual.update(block)
                    if total != SIZE or actual.digest() != expected:
                        raise RuntimeError(f"pack mismatch after {total} bytes")
                if child.wait(timeout=10) != 0:
                    raise RuntimeError("TCP sender failed")
            finally:
                if child.poll() is None:
                    child.kill()
    if manifest.read_bytes() != b"peer":
        raise RuntimeError("sender did not save the peer manifest")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        helper = root / "tallowx-net"
        subprocess.run(
            ["rustc", "-O", "scripts/tallowx-net.rs", "-o", helper], check=True
        )
        for length in (64 * MIB + 1, 1 << 32, (1 << 64) - 1):
            reject_oversized_manifest(helper, root, length)
        local = root / "large.inventory"
        with local.open("wb") as stream:
            stream.truncate(64 * MIB + 1)
        out = root / "must-not-exist.pack"
        result = subprocess.run(
            [helper, "serve", "0", local, out], capture_output=True, timeout=10
        )
        if (result.returncode != 1 or b"local manifest exceeds 64 MiB" not in result.stderr
                or b"listening" in result.stdout or out.exists()):
            raise RuntimeError("server did not reject oversized inventory before listening")
        receive_pack(helper, root, False)
        receive_pack(helper, root, True)
        exercise(helper, root)
        print(f"Verified {SIZE} pack bytes under a {CAP} byte address-space cap")
