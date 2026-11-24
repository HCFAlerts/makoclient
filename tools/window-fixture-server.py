#!/usr/bin/env python3
"""Offline-mode 1.8.9 server that opens windows on command and prints what the client sends.

    python3 tools/window-fixture-server.py [port] [--control PATH]

It joins one client to a flat stone world. Lines written to the control pipe are
"<packet id hex> <body hex>" and are sent as they are. Inventory packets from the
client (close, click, confirm, plugin message, ...) are printed as hex. Every
window click is confirmed, accepted unless a line "reject" was written before.
"""
import importlib.util
import os
import pathlib
import socket
import struct
import sys
import threading
import time

spec = importlib.util.spec_from_file_location("ui", pathlib.Path(__file__).with_name("ui-fixture-server.py"))
ui = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ui)

CONTROL = ui.text_option("--control", "/tmp/mako-window-control")
NAMES = {0x0B: "action", 0x0D: "close", 0x0E: "click", 0x0F: "confirm", 0x10: "creative", 0x11: "enchant", 0x17: "plugin", 0x02: "use_entity"}
ACCEPT = True


def send(sock, lock, packet_id, body):
    with lock:
        sock.sendall(ui.frame(packet_id, body))


def receive(sock, lock, stop):
    try:
        while not stop.is_set():
            data = ui.read_frame(sock)
            if data[0] in NAMES:
                print(f"{time.time():.3f} {NAMES[data[0]]} {data[1:].hex()}", flush=True)
            if data[0] == 0x0E:
                window, _, _, action = struct.unpack(">BhbH", data[1:7])
                send(sock, lock, 0x32, struct.pack(">BH?", window, action, ACCEPT))
    except (ConnectionError, OSError):
        stop.set()


def control(sock, lock, stop):
    global ACCEPT
    while not stop.is_set():
        with open(CONTROL, encoding="ascii") as pipe:
            for line in pipe:
                parts = line.split()
                if not parts:
                    continue
                if parts[0] in ("accept", "reject"):
                    ACCEPT = parts[0] == "accept"
                    continue
                try:
                    send(sock, lock, int(parts[0], 16), bytes.fromhex("".join(parts[1:])))
                except OSError:
                    return


def serve(sock):
    if ui.read_frame(sock)[-1] != 2:
        return
    ui.read_frame(sock)
    lock = threading.Lock()
    sock.sendall(ui.frame(0x02, ui.string("00000000-0000-3000-8000-000000000001") + ui.string("MakoDev")))
    sock.sendall(ui.join_game())
    sock.sendall(ui.frame(0x05, struct.pack(">q", 0)))
    sock.sendall(ui.position_look(0.5, 4.0, 0.5, 0.0, 0.0))
    for cx in range(-3, 4):
        for cz in range(-3, 4):
            sock.sendall(ui.chunk(cx, cz))
    stop = threading.Event()
    threading.Thread(target=receive, args=(sock, lock, stop), daemon=True).start()
    threading.Thread(target=control, args=(sock, lock, stop), daemon=True).start()
    print("joined", flush=True)
    tick = 0
    while not stop.is_set():
        send(sock, lock, 0x00, ui.varint(tick))
        tick += 1
        time.sleep(1.0)
    print("left", flush=True)


def main():
    if not os.path.exists(CONTROL):
        os.mkfifo(CONTROL)
    listener = socket.socket()
    listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    listener.bind((ui.HOST, ui.PORT))
    listener.listen(1)
    print(f"window fixture server on {ui.HOST}:{ui.PORT}", flush=True)
    while True:
        conn, _ = listener.accept()
        try:
            serve(conn)
        except (ConnectionError, OSError) as error:
            print(f"connection ended: {error}", flush=True)
        finally:
            conn.close()


if __name__ == "__main__":
    main()
