#!/usr/bin/env python3
"""Offline 1.8.9 server that builds a lobby scene: holograms, armor stands, a map wall and a pack.

It joins one client to a flat world and then spawns:
  - a visible armor stand, an invisible one, an invisible one wearing a skull,
    small and marker stands, with and without custom names;
  - hologram lines (invisible stands with a custom name and always-show name);
  - armor stands holding an iron sword and an apple, dropped items (single, stack of 5 and
    of 40), an item riding an invisible stand, and item frames holding a sword and empty;
  - hologram lines spawned the way packet-based plugins do it: Spawn Mob with type 30
    (armor stand), invisible, with a custom name;
  - an invisible giant holding an emerald, like a fountain decoration;
  - a 3x2 wall of item frames with maps; the first three maps arrive before
    the frames, the rest after;
  - a Resource Pack Send that points to a local HTTP zip built here from our own art.

    python3 tools/lobby-fixture-server.py PORT [HTTP_PORT]

Then run: cargo run -p mako-client -- --connect 127.0.0.1:PORT
"""
import hashlib
import importlib.util
import io
import os
import struct
import sys
import threading
import time
import zipfile
import zlib
from http.server import BaseHTTPRequestHandler, HTTPServer

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("fixture", os.path.join(here, "ui-fixture-server.py"))
fx = importlib.util.module_from_spec(spec)
sys.argv = [sys.argv[0]] + sys.argv[1:2]
spec.loader.exec_module(fx)

frame, varint, string = fx.frame, fx.varint, fx.string
HOST = "127.0.0.1"
ARMOR_STAND = 78
ITEM_FRAME = 71
FILLED_MAP = 358
SKULL = 397
ITEM = 2
IRON_SWORD = 267
APPLE = 260
STONE = 1
EMERALD = 388
MOB_ARMOR_STAND = 30
GIANT = 53
FRAME_Y = 5
WALL_Z = 12
COLUMNS, ROWS = 3, 2


def png(width, height, rgb):
    raw = b"".join(b"\x00" + bytes(rgb) * width for _ in range(height))

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


def build_pack():
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as pack:
        pack.writestr("pack.mcmeta", '{"pack":{"pack_format":1,"description":"Mako lobby fixture"}}')
        pack.writestr("assets/minecraft/textures/blocks/stone.png", png(16, 16, (255, 0, 255)))
    return out.getvalue()


PACK = build_pack()
PACK_HASH = hashlib.sha1(PACK).hexdigest()


class PackHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Length", str(len(PACK)))
        self.end_headers()
        self.wfile.write(PACK)

    def log_message(self, *_):
        pass


def fixed(value):
    return struct.pack(">i", int(value * 32))


def slot(item=None, damage=0, count=1):
    if item is None:
        return struct.pack(">h", -1)
    return struct.pack(">hbh", item, count, damage) + b"\x00"


def spawn_object(eid, kind, x, y, z, yaw=0, data=0):
    body = varint(eid) + bytes([kind]) + fixed(x) + fixed(y) + fixed(z)
    body += struct.pack(">bb", 0, yaw) + struct.pack(">i", data)
    if data:
        body += struct.pack(">hhh", 0, 0, 0)
    return frame(0x0E, body)


def meta_entries(entries):
    body = b""
    for index, kind, value in entries:
        body += bytes([(kind << 5) | index])
        if kind == 0:
            body += struct.pack(">b", value)
        elif kind == 4:
            body += string(value)
        elif kind == 5:
            body += value
    return body + b"\x7f"


def metadata(eid, entries):
    return frame(0x1C, varint(eid) + meta_entries(entries))


def spawn_mob(eid, kind, x, y, z, entries):
    body = varint(eid) + bytes([kind]) + fixed(x) + fixed(y) + fixed(z)
    body += struct.pack(">bbb", 0, 0, 0) + struct.pack(">hhh", 0, 0, 0)
    return frame(0x0F, body + meta_entries(entries))


def equipment(eid, where, item, damage=0):
    return frame(0x04, varint(eid) + struct.pack(">h", where) + slot(item, damage))


def map_packet(map_id, colour_base, columns=128, rows=128):
    data = bytes(((colour_base + (x // 16 + y // 16) % 4) * 4 + 2) & 0xFF for y in range(rows) for x in range(columns))
    body = varint(map_id) + b"\x00" + varint(0) + bytes([columns, rows, 0, 0]) + varint(len(data)) + data
    return frame(0x34, body)


def stand(eid, x, z, flags=0, name=None, always=True, invisible=False, head=None, held=None):
    packets = [spawn_object(eid, ARMOR_STAND, x, 4, z)]
    entries = [(10, 0, flags)]
    if invisible:
        entries.append((0, 0, 0x20))
    if name is not None:
        entries.append((2, 4, name))
        entries.append((3, 0, 1 if always else 0))
    packets.append(metadata(eid, entries))
    if head is not None:
        packets.append(equipment(eid, 4, head))
    if held is not None:
        packets.append(equipment(eid, 0, held))
    return packets


def attach(eid, vehicle):
    return frame(0x1B, struct.pack(">iib", eid, vehicle, 0))


def dropped(eid, x, y, z, item, count=1, damage=0):
    return [
        spawn_object(eid, ITEM, x, y, z, 0, 1),
        metadata(eid, [(10, 5, slot(item, damage, count))]),
    ]


def items():
    out = []
    out += stand(3201, 15.5, 6.5, flags=4, held=IRON_SWORD)
    out += stand(3202, 17.5, 6.5, flags=4, invisible=True, held=IRON_SWORD)
    out += stand(3203, 19.5, 6.5, head=SKULL, held=APPLE)
    out += dropped(3210, 15.5, 4.2, 9.5, IRON_SWORD)
    out += dropped(3211, 17.5, 4.2, 9.5, APPLE, count=5)
    out += dropped(3212, 19.5, 4.2, 9.5, STONE, count=40)
    out += stand(3220, 21.5, 6.5, invisible=True)
    out += dropped(3221, 21.5, 7.0, 6.5, IRON_SWORD)
    out.append(attach(3221, 3220))
    frame_id = 3230
    out.append(spawn_object(frame_id, ITEM_FRAME, 21.5, FRAME_Y, WALL_Z, 0, 2))
    out.append(metadata(frame_id, [(8, 5, slot(IRON_SWORD)), (9, 0, 1)]))
    out.append(spawn_object(frame_id + 1, ITEM_FRAME, 23.5, FRAME_Y, WALL_Z, 0, 2))
    return out


def scene():
    out = []
    out += stand(3001, 2.5, 6.5, flags=4)
    out += stand(3002, 4.5, 6.5, flags=4, invisible=True)
    out += stand(3003, 6.5, 6.5, invisible=True, head=SKULL)
    out += stand(3004, 8.5, 6.5, flags=1, name="§cSmall named", always=True)
    out += stand(3005, 10.5, 6.5, flags=16 | 4, name="Marker", always=True)
    out += stand(3006, 12.5, 6.5, name="Hidden name", always=False)
    for i, (text, y) in enumerate((("§aV2.1 UPDATE!", 5.9), ("§f0 Playing", 5.6), ("§e§lBedWars", 5.3))):
        out += stand(3010 + i, 3.5, 3.5, flags=0, name=text, invisible=True)
    for i, (text, y) in enumerate((("§6§lPerks & Upgrades", 4.6), ("§7Right click to Open!", 4.3))):
        entries = [(0, 0, 0x20), (2, 4, text), (3, 0, 1), (10, 0, 0)]
        out.append(spawn_mob(3020 + i, MOB_ARMOR_STAND, -1.5, y, 4.5, entries))
    out.append(spawn_mob(3030, GIANT, -6.5, 4, 12.5, [(0, 0, 0x20)]))
    out.append(equipment(3030, 0, EMERALD))
    return out


def wall():
    before = [map_packet(500 + i, i * 3 + 1) for i in range(3)]
    frames = []
    eid = 3100
    for row in range(ROWS):
        for column in range(COLUMNS):
            index = row * COLUMNS + column
            frames.append(spawn_object(eid, ITEM_FRAME, 2.5 + column, FRAME_Y + 1 - row, WALL_Z, 0, 2))
            frames.append(metadata(eid, [(8, 5, slot(FILLED_MAP, 500 + index)), (9, 0, 0)]))
            eid += 1
    after = [map_packet(500 + i, i * 3 + 1) for i in range(3, COLUMNS * ROWS)]
    return before, frames, after


def serve(sock, http_port):
    handshake = fx.read_frame(sock)
    if handshake[-1] != 2:
        return
    fx.read_frame(sock)
    sock.sendall(frame(0x02, string("00000000-0000-3000-8000-000000000001") + string("MakoDev")))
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
                packet = fx.read_frame(sock)
                if packet and packet[0] == 0x19:
                    print(f"resource pack status packet: {packet.hex()}", flush=True)
        except (ConnectionError, OSError):
            stop.set()

    threading.Thread(target=drain, daemon=True).start()
    time.sleep(2.0)
    before, frames, after = wall()
    for packet in before:
        sock.sendall(packet)
    for packet in scene() + items() + frames:
        sock.sendall(packet)
        time.sleep(0.02)
    time.sleep(1.0)
    for packet in after:
        sock.sendall(packet)
    sock.sendall(frame(0x48, string(f"http://{HOST}:{http_port}/pack.zip") + string(PACK_HASH)))
    print("scene sent", flush=True)
    while not stop.is_set():
        time.sleep(0.5)


def main():
    port = int(sys.argv[1])
    http_port = int(os.environ.get("MAKO_PACK_PORT", port + 1))
    http = HTTPServer((HOST, http_port), PackHandler)
    threading.Thread(target=http.serve_forever, daemon=True).start()
    listener = __import__("socket").socket()
    listener.setsockopt(__import__("socket").SOL_SOCKET, __import__("socket").SO_REUSEADDR, 1)
    listener.bind((HOST, port))
    listener.listen(1)
    conn, _ = listener.accept()
    try:
        serve(conn, http_port)
    except (ConnectionError, OSError) as error:
        print(f"connection ended: {error}", flush=True)
    finally:
        conn.close()


if __name__ == "__main__":
    main()
