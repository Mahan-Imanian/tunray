# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
"""A filter and the servers behind it, for ../decoy.rs. Run by up.sh as root on Linux.

A connection is judged by the first ClientHello seen on it, before packets with a low TTL are dropped. If that hello
names the blocked site, or isn't whole, nothing on the connection is answered, or with the argument `page` a plain web
page and a reset are. The servers speak VLESS and answer every request themselves with HTTP 204. The one on port 4444
asks for a second hello each time, and 4445 is nearer than its distance says (see up.sh).
"""
import socket
import ssl
import struct
import sys
import threading
import time

BLOCKED = b"blocked.test"
PORTS = (4443, 4444, 4445)
PAGE = sys.argv[1:] == ["page"]
blocked = {}


def server_name(p):
    try:
        if p[0] != 0x16 or p[5] != 1:
            return None
        q = 43
        q += 1 + p[q]
        q += 2 + struct.unpack(">H", p[q : q + 2])[0]
        q += 1 + p[q]
        q += 2
        while True:
            kind, size = struct.unpack(">HH", p[q : q + 4])
            if kind == 0:
                return p[q + 9 : q + 9 + struct.unpack(">H", p[q + 7 : q + 9])[0]]
            q += 4 + size
    except (IndexError, struct.error):
        return None


def watch():
    s = socket.socket(socket.AF_PACKET, socket.SOCK_RAW, socket.ntohs(3))
    while True:
        frame, where = s.recvfrom(65535)
        ip = frame[14:]
        if where[2] == socket.PACKET_OUTGOING or frame[12:14] != b"\x08\x00" or ip[9] != 6:
            continue
        tcp = ip[(ip[0] & 15) * 4 : struct.unpack(">H", ip[2:4])[0]]
        source, port = struct.unpack(">HH", tcp[:4])
        if port not in PORTS:
            continue
        if tcp[13] & 2:
            blocked.pop(source, None)
        data = tcp[(tcp[12] >> 4) * 4 :]
        if data and source not in blocked:
            name = server_name(data)
            blocked[source] = name in (None, BLOCKED)
            print(source, "ttl", ip[8], "names", name, "blocked" if blocked[source] else "let through", flush=True)


def vless(s):
    s.sendall(b"\0\0")
    # The first request may come in one piece with the VLESS header.
    while data := s.recv(4096):
        if b"HTTP/1.1" in data:
            s.sendall(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n")


def serve(c, source, port):
    try:
        c.settimeout(20)
        c.recv(1, socket.MSG_PEEK)
        time.sleep(0.01)
        if blocked.get(source, True):
            if PAGE:
                c.sendall(b"HTTP/1.1 302 Found\r\nLocation: http://blocked.test/\r\nContent-Length: 0\r\n\r\n")
                time.sleep(0.05)
                c.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
                return
            time.sleep(20)
            return
        with (again if port == 4444 else context).wrap_socket(c, server_side=True) as s:
            vless(s)
    except OSError as e:
        print(source, e, flush=True)
    finally:
        c.close()


def listen(port):
    with socket.create_server(("0.0.0.0", port), backlog=256) as l:
        while True:
            c, a = l.accept()
            threading.Thread(target=serve, args=(c, a[1], port), daemon=True).start()


context, again = (ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER) for _ in range(2))
for c in (context, again):
    c.load_cert_chain("/tmp/decoy-lab.pem")
# No browser sends a key for this curve in its first hello.
again.set_ecdh_curve("secp384r1")
threading.Thread(target=watch, daemon=True).start()
for p in PORTS:
    threading.Thread(target=listen, args=(p,), daemon=True).start()
threading.Event().wait()
