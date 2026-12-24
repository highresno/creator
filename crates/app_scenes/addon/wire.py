# SPDX-License-Identifier: GPL-3.0-or-later
"""How the video app and Blender talk: JSON with its length in front, on a socket that only this computer can reach."""

import json
import socket
import struct

VERSION = 1
LONGEST = 256 << 20


def connect(port, token, role, **more):
    """Says who we are. The app hangs up on whoever does not know the word it gave out."""
    sock = socket.create_connection(("127.0.0.1", port), timeout=5)
    sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    send(sock, {"say": "hello", "version": VERSION, "token": token, "role": role, **more})
    sock.settimeout(None)
    return sock


def send(sock, message):
    data = json.dumps(message, allow_nan=False).encode()
    sock.sendall(struct.pack("<I", len(data)) + data)


def receive(sock):
    """The next message, or None when the other side is gone."""
    head = _exactly(sock, 4)
    if head is None:
        return None
    (length,) = struct.unpack("<I", head)
    data = _exactly(sock, length) if length <= LONGEST else None
    return None if data is None else json.loads(data)


def _exactly(sock, count):
    parts = bytearray()
    while len(parts) < count:
        try:
            part = sock.recv(min(count - len(parts), 1 << 16))
        except OSError:
            return None
        if not part:
            return None
        parts += part
    return bytes(parts)
