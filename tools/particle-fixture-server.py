#!/usr/bin/env python3
"""Offline 1.8.9 server that triggers particles, for the particle probe of tools/oracle-189.

It joins one client to a flat world, then sends one test event every 300 ms. Before
each event it sends a Time Update whose world age is the event number, so the probe
log of the real client (mako.particles.out) can be matched to the event list that
this script prints.

    python3 tools/particle-fixture-server.py PORT
"""
import importlib.util
import os
import struct
import sys
import threading
import time

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("fixture", os.path.join(here, "ui-fixture-server.py"))
fx = importlib.util.module_from_spec(spec)
sys.argv = [sys.argv[0]] + sys.argv[1:2]
spec.loader.exec_module(fx)

frame, varint = fx.frame, fx.varint


def position(x, y, z):
    return struct.pack(">Q", ((x & 0x3FFFFFF) << 38) | ((y & 0xFFF) << 26) | (z & 0x3FFFFFF))


def particle(pid, x, y, z, off=(0.0, 0.0, 0.0), speed=0.0, count=1, data=(), far=False):
    body = struct.pack(">i?fffffffi", pid, far, x, y, z, off[0], off[1], off[2], speed, count)
    for value in data:
        body += varint(value)
    return frame(0x2A, body)


def effect(eid, x, y, z, data):
    return frame(0x28, struct.pack(">i", eid) + position(x, y, z) + struct.pack(">i?", data, False))


def explosion(x, y, z, radius, records):
    body = struct.pack(">ffffi", x, y, z, radius, len(records))
    for r in records:
        body += struct.pack(">bbb", *r)
    body += struct.pack(">fff", 0.0, 0.0, 0.0)
    return frame(0x27, body)


def animation(entity, kind):
    return frame(0x0B, varint(entity) + bytes([kind]))


def potion_colour(entity, colour, ambient):
    body = varint(entity) + bytes([0x47]) + struct.pack(">i", colour)
    body += bytes([0x08]) + bytes([1 if ambient else 0]) + b"\x7f"
    return frame(0x1C, body)


def sharpness_sword():
    nbt = b"\x0a\x00\x00" + b"\x09\x00\x04ench" + b"\x0a" + struct.pack(">i", 1)
    nbt += b"\x02\x00\x02id" + struct.pack(">h", 16) + b"\x02\x00\x03lvl" + struct.pack(">h", 5)
    nbt += b"\x00\x00"
    return frame(0x2F, struct.pack(">bhhbh", 0, 36, 276, 1, 0) + nbt)


def events():
    out = []
    at = (5.5, 6.0, 5.5)
    for pid in range(0, 42):
        data = {36: (264, 0), 37: (1,), 38: (1,)}.get(pid, ())
        out.append((f"particle {pid} count 1 speed 0", particle(pid, *at, data=data)))
    for pid in (9, 10, 11, 26, 13, 30, 23, 5, 4, 24, 25, 3, 12, 27):
        out.append((f"particle {pid} count 0 offset (0.1,0.2,0.3) speed 1", particle(pid, *at, off=(0.1, 0.2, 0.3), speed=1.0, count=0)))
    for pid in (9, 11, 20):
        out.append((f"particle {pid} count 10 offset 0.5 speed 0.1", particle(pid, *at, off=(0.5, 0.5, 0.5), speed=0.1, count=10)))
    out.append(("particle 37 count 5 block 98 (stonebrick)", particle(37, *at, off=(0.5, 0.5, 0.5), speed=0.1, count=5, data=(98,))))
    out.append(("particle 9 count 100000 (clamp)", particle(9, *at, off=(0.5, 0.5, 0.5), speed=0.1, count=100000)))
    out.append(("particle 9 count 100000 long distance", particle(9, *at, off=(0.5, 0.5, 0.5), speed=0.1, count=100000, far=True)))
    for eid, data in ((2001, 1), (2001, 98), (2002, 16421), (2002, 16386), (2000, 4), (2003, 0), (2004, 0), (2005, 0), (2005, 5)):
        out.append((f"effect {eid} data {data}", effect(eid, 5, 3, 5, data)))
    out.append(("explosion radius 4 with 3 blocks", explosion(5.5, 5.0, 5.5, 4.0, [(0, 0, 0), (1, 0, 0), (0, 1, 0)])))
    out.append(("explosion radius 1", explosion(5.5, 5.0, 5.5, 1.0, [])))
    out.append(("animation 4 (crit) on entity 10", animation(10, 4)))
    out.append(("animation 5 (magic crit) on entity 10", animation(10, 5)))
    out.append(("potion colour red on entity 10 (2 s)", potion_colour(10, 0xFF0000, False)))
    out.append(("ambient potion colour on entity 10 (2 s)", potion_colour(10, 0x00FF00, True)))
    return out


def serve(sock):
    handshake = fx.read_frame(sock)
    if handshake[-1] != 2:
        return
    fx.read_frame(sock)
    sock.sendall(frame(0x02, fx.string("00000000-0000-3000-8000-000000000001") + fx.string("MakoDev")))
    sock.sendall(fx.join_game())
    sock.sendall(frame(0x05, struct.pack(">q", 0)))
    sock.sendall(fx.position_look(0.5, 4.0, 0.5, 0.0, 0.0))
    for cx in range(-2, 3):
        for cz in range(-2, 3):
            sock.sendall(fx.chunk(cx, cz))
    stop = threading.Event()

    def drain():
        try:
            while not stop.is_set():
                fx.read_frame(sock)
        except (ConnectionError, OSError):
            stop.set()

    threading.Thread(target=drain, daemon=True).start()
    sock.sendall(fx.spawn_player(10, 201, 3.0, 4.0, 8.0, 200))
    time.sleep(6.0)
    for index, (name, packet) in enumerate(events()):
        if stop.is_set():
            return
        sock.sendall(frame(0x03, struct.pack(">qq", index, 0)))
        print(f"{index}\t{name}", flush=True)
        sock.sendall(packet)
        time.sleep(2.0 if "potion colour" in name else 0.3)
    sock.sendall(frame(0x03, struct.pack(">qq", 900, 0)))
    sock.sendall(sharpness_sword())
    print("900\tsharpness sword in the hotbar; probe attacks follow", flush=True)
    while not stop.is_set():
        time.sleep(0.5)


def main():
    port = int(sys.argv[1])
    listener = __import__("socket").socket()
    listener.setsockopt(__import__("socket").SOL_SOCKET, __import__("socket").SO_REUSEADDR, 1)
    listener.bind(("127.0.0.1", port))
    listener.listen(1)
    conn, _ = listener.accept()
    try:
        serve(conn)
    except (ConnectionError, OSError) as error:
        print(f"connection ended: {error}", flush=True)
    finally:
        conn.close()


if __name__ == "__main__":
    main()
