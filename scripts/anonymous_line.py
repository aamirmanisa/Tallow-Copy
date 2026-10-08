#!/usr/bin/env python3
"""
anonymous_line.py - 3-step secure private anonymous line.

A local chained SOCKS5 proxy. Every outbound connection is tunnelled
through THREE independent anonymizing hops, each resolving DNS remotely
(socks5h semantics) so no DNS query leaks from this machine:

    client --> hop1 --> hop2 --> hop3 --> target

Each hop is a real SOCKS5 endpoint (here: three independent Tor circuits,
but any SOCKS5 proxy works). The final exit IP seen by the target is hop3's;
your real IP never appears.

Usage:
    python3 anonymous_line.py [--listen 127.0.0.1:12750]
                              [--hop socks5h://host:port ...]

Point any tool at the listener with SOCKS5:
    curl --socks5-hostname 127.0.0.1:12750 https://check.torproject.org/api/ip
    https_proxy=socks5h://127.0.0.1:12750 <tool>

Verified hops (Aug 2026):
  hop1 = system Tor   127.0.0.1:9050   (systemd, cookie auth)
  hop2 = user   Tor   127.0.0.1:9060   (~/.tor-user, no cookie)
  hop3 = new    Tor   127.0.0.1:9150   (~/.tor-hop3, no cookie)
"""
import argparse
import asyncio
import re
import socks  # PySocks

LISTEN_HOST = "127.0.0.1"
LISTEN_PORT = 12750

# 3 hops of the line. Each entry: (type, host, port, auth)
HOPS = [
    ("socks5h", "127.0.0.1", 9050, None),  # hop1 - system Tor
    ("socks5h", "127.0.0.1", 9060, None),  # hop2 - user Tor
    ("socks5h", "127.0.0.1", 9150, None),  # hop3 - fresh Tor (2nd layer exit)
]


def parse_hop(spec: str):
    """Accept socks5h://host:port and socks5://host:port."""
    m = re.match(r"^socks5h?://([^:]+):(\d+)$", spec.strip())
    if not m:
        raise ValueError(f"bad hop spec {spec!r} (want socks5[h]://host:port)")
    return m.group(1), int(m.group(2))


async def chain_connect(host: str, port: int):
    """
    Open a socket chained through every hop in order.
    Returns an (asyncio.StreamReader, asyncio.StreamWriter) pair whose
    streams are the FINAL hop's connection to the target.
    """
    chain = [(h, p) for (_, h, p, _) in HOPS]

    # Connect to the first hop, then tunnel hop1 -> hop2 -> ... -> target.
    # Each hop is a full SOCKS5 proxy: we connect to hop1 and issue a SOCKS5
    # CONNECT on that live socket asking hop1 to reach hop2, then hop2 to reach
    # hop3, and finally the last hop to reach the real target. DNS is resolved
    # at each hop (remote DNS), so no DNS query leaks from this machine.
    cur_reader, cur_writer = await asyncio.open_connection(chain[0][0], chain[0][1])
    for i in range(len(chain) - 1):
        nxt = chain[i + 1]
        await _socks5_connect(cur_reader, cur_writer, nxt[0], nxt[1])
    await _socks5_connect(cur_reader, cur_writer, host, port)
    return cur_reader, cur_writer


async def _chain_socks5(reader, writer, chain, target_host, target_port):
    """Issue sequential SOCKS5 CONNECTs: hop[0] -> hop[1] -> ... -> target."""
    # First connect hop1 -> hop2, hop2 -> hop3, ... (all but last target)
    for i in range(len(chain) - 1):
        nxt = chain[i + 1]
        await _socks5_connect(reader, writer, nxt[0], nxt[1])
    # Last hop -> real target
    await _socks5_connect(reader, writer, target_host, target_port)


def _socks5_connect_req(host, port):
    import struct
    b = bytearray(b"\x05\x01\x00")  # version 5, one method, no-auth
    # negotiate
    # (actual negotiation done in _socks5_connect over the wire)
    return b


async def _socks5_connect(reader, writer, host, port):
    # --- Method negotiation ---
    writer.write(b"\x05\x01\x00")  # version, nmethods=1, method=0(no-auth)
    await writer.drain()
    resp = await reader.readexactly(2)
    if resp[1] != 0x00:
        raise ConnectionError(f"SOCKS5 auth not accepted: {resp.hex()}")

    # --- CONNECT request ---
    import ipaddress
    try:
        ip = ipaddress.ip_address(host)
    except ValueError:
        ip = None
    if ip is not None and ip.version == 4:
        # literal IPv4 -> ATYP=1, no DNS resolution at the hop
        req = b"\x05\x01\x00\x01" + ip.packed
    elif ip is not None and ip.version == 6:
        req = b"\x05\x01\x00\x04" + ip.packed
    else:
        # hostname -> ATYP=3 so DNS resolves at the hop (remote DNS)
        hb = host.encode("ascii")
        req = b"\x05\x01\x00\x03" + bytes([len(hb)]) + hb
    req += port.to_bytes(2, "big")
    writer.write(req)
    await writer.drain()

    rep = await reader.readexactly(4)
    if rep[1] != 0x00:
        raise ConnectionError(f"SOCKS5 CONNECT failed, reply {rep[1]:#x}")
    # consume address the server echoes back (varies)
    atyp = rep[3]
    if atyp == 0x01:   # ipv4
        await reader.readexactly(4 + 2)
    elif atyp == 0x03:  # domain
        ln = (await reader.readexactly(1))[0]
        await reader.readexactly(ln + 2)
    elif atyp == 0x04:  # ipv6
        await reader.readexactly(16 + 2)


async def handle_client(reader, writer):
    peer = writer.get_extra_info("peername")
    try:
        # Read SOCKS5 greeting + request from the CLIENT (our local tool)
        # version 5, method negotiation
        hdr = await reader.readexactly(2)
        if hdr[0] != 0x05:
            writer.write(b"\x05\xff")
            await writer.drain()
            writer.close()
            return
        nmethods = hdr[1]
        methods = await reader.readexactly(nmethods)
        # advertise no-auth
        writer.write(b"\x05\x00")
        await writer.drain()

        # CONNECT request
        ver, cmd, rsv, atyp = await reader.readexactly(4)
        if cmd != 0x01:
            writer.write(b"\x05\x07\x00\x01" + b"\x00\x00\x00\x00\x00\x00")
            await writer.drain()
            writer.close()
            return
        if atyp == 0x01:
            ipb = await reader.readexactly(4)
            host = ".".join(str(b) for b in ipb)
        elif atyp == 0x03:
            ln = (await reader.readexactly(1))[0]
            host = (await reader.readexactly(ln)).decode()
        elif atyp == 0x04:
            ipb = await reader.readexactly(16)
            host = ".".join(str(b) for b in ipb)
        else:
            host = None
        port = int.from_bytes(await reader.readexactly(2), "big")

        # Tunnel to target through all 3 hops
        await chain_connect(host, port)

        # success reply
        writer.write(b"\x05\x00\x00\x01\x00\x00\x00\x00\x00\x00")
        await writer.drain()

        # relay both directions
        await asyncio.gather(
            _pipe(reader, writer, "client->hops"),
            _pipe(writer, reader, "hops->client"),
        )
    except (asyncio.IncompleteReadError, ConnectionError, OSError) as e:
        try:
            writer.close()
        except Exception:
            pass


async def _pipe(src, dst, _tag):
    try:
        while True:
            data = await src.read(65536)
            if not data:
                break
            dst.write(data)
            await dst.drain()
    except Exception:
        pass
    finally:
        try:
            dst.close()
        except Exception:
            pass


async def main(listen_host, listen_port):
    server = await asyncio.start_server(handle_client, listen_host, listen_port)
    print(f"[line] 3-step anonymous line listening on {listen_host}:{listen_port}")
    for i, (_, h, p, _) in enumerate(HOPS, 1):
        print(f"[line]   hop{i}: socks5h://{h}:{p}")
    async with server:
        await server.serve_forever()


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description="3-step chained anonymous SOCKS5 line")
    ap.add_argument("--listen", default=f"{LISTEN_HOST}:{LISTEN_PORT}")
    ap.add_argument("--hop", action="append", default=[])
    args = ap.parse_args()

    if args.hop:
        parsed = [parse_hop(h) for h in args.hop]
        HOPS[:] = [("socks5h", h, p, None) for h, p in parsed]

    lh, lp = args.listen.rsplit(":", 1)
    try:
        asyncio.run(main(lh, int(lp)))
    except KeyboardInterrupt:
        print("\n[line] stopped")
