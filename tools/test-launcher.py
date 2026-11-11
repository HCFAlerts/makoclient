#!/usr/bin/env python3
import argparse
import base64
from contextlib import contextmanager
import errno
import json
import os
from pathlib import Path
import shutil
import signal
import socket
import struct
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parent.parent


@contextmanager
def temporary_profile():
    directory = tempfile.mkdtemp(prefix='mako-launcher-ui-')
    try:
        yield directory
    finally:
        deadline = time.monotonic() + 10
        while True:
            try:
                shutil.rmtree(directory)
                break
            except FileNotFoundError:
                break
            except OSError as error:
                if error.errno not in (errno.ENOTEMPTY, errno.EBUSY) or time.monotonic() > deadline:
                    raise
                time.sleep(0.1)


def varint(value):
    out = bytearray()
    while True:
        byte = value & 127
        value >>= 7
        out.append(byte | (128 if value else 0))
        if not value:
            return bytes(out)


def string(value):
    data = value.encode()
    return varint(len(data)) + data


def read_exact(connection, length):
    result = bytearray()
    while len(result) < length:
        part = connection.recv(length - len(result))
        if not part:
            raise EOFError()
        result.extend(part)
    return bytes(result)


def read_varint(connection):
    result = 0
    for i in range(5):
        byte = read_exact(connection, 1)[0]
        result |= (byte & 127) << (7 * i)
        if not byte & 128:
            return result
    raise ValueError('Oversized VarInt')


def read_packet(connection):
    size = read_varint(connection)
    assert 0 < size <= 2 * 1024 * 1024
    return read_exact(connection, size)


def packet(connection, identifier, payload):
    data = varint(identifier) + payload
    connection.sendall(varint(len(data)) + data)


class TestServer:
    def __init__(self):
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.listener.listen(1)
        self.listener.settimeout(30)
        self.port = self.listener.getsockname()[1]
        self.movement = threading.Event()
        self.disconnect = threading.Event()
        self.errors = []
        self.username = None
        self.connection = None
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def run(self):
        try:
            self.connection, _ = self.listener.accept()
            connection = self.connection
            connection.settimeout(10)
            handshake = read_packet(connection)
            assert handshake[:2] == b'\x00\x2f'
            login = read_packet(connection)
            assert login[0] == 0
            self.username = login[2:].decode()
            packet(connection, 2, string('11111111-2222-3333-4444-555555555555') + string(self.username))
            packet(connection, 1, struct.pack('>iBbBB', 1, 0, 0, 0, 20) + string('flat') + b'\0')
            blocks = b'\x10\0' * 256 + b'\0\0' * 3840
            column = blocks + bytes(2048) + b'\xff' * 2048 + bytes(256)
            packet(connection, 0x21, struct.pack('>iiBH', 0, 0, 1, 1) + varint(len(column)) + column)
            packet(connection, 8, struct.pack('>dddffB', 8.5, 2.0, 8.5, 0.0, 0.0, 0))
            received = 0
            while received < 4:
                if read_packet(connection)[0] in (3, 4, 5, 6):
                    received += 1
            self.movement.set()
            assert self.disconnect.wait(20), 'Test did not request disconnect'
            packet(connection, 0x40, string(json.dumps({'text': 'Launcher smoke test disconnect'})))
            time.sleep(0.5)
        except Exception as error:
            self.errors.append(repr(error))
        finally:
            if self.connection:
                self.connection.close()
            self.listener.close()

    def close(self):
        self.disconnect.set()
        if self.connection:
            try:
                self.connection.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
        self.listener.close()
        self.thread.join(timeout=2)


class Driver:
    def __init__(self, port):
        self.port = port
        self.session = None

    def request(self, method, path, data=None):
        request = urllib.request.Request(
            f'http://127.0.0.1:{self.port}{path}', method=method,
            data=None if data is None else json.dumps(data).encode(),
            headers={'Content-Type': 'application/json'},
        )
        try:
            with urllib.request.urlopen(request, timeout=45) as response:
                value = json.load(response)['value']
        except urllib.error.HTTPError as error:
            raise RuntimeError(error.read().decode()) from error
        if isinstance(value, dict) and 'error' in value and 'message' in value:
            raise RuntimeError(value)
        return value

    def start(self, executable):
        value = self.request('POST', '/session', {'capabilities': {'alwaysMatch': {
            'tauri:options': {'application': str(executable)},
        }}})
        self.session = value['sessionId']
        self.wait("document.body.dataset.ready === 'true'")
        self.request('POST', self.path('/execute/async'), {
            'script': 'const done = arguments[arguments.length - 1]; document.fonts.ready.then(() => done(true));', 'args': [],
        })

    def path(self, suffix):
        return f'/session/{self.session}{suffix}'

    def execute(self, script, *args):
        return self.request('POST', self.path('/execute/sync'), {'script': script, 'args': list(args)})

    def ipc(self, command, args=None):
        return self.request('POST', self.path('/execute/async'), {
            'script': 'const done = arguments[arguments.length - 1]; window.__TAURI__.core.invoke(arguments[0], arguments[1]).then(value => done({ok: value}), error => done({error: String(error)}));',
            'args': [command, args or {}],
        })

    def element(self, selector):
        result = self.request('POST', self.path('/element'), {'using': 'css selector', 'value': selector})
        return result['element-6066-11e4-a52e-4f735466cecf']

    def click(self, selector):
        self.wait(f'document.querySelector({json.dumps(selector)}).getClientRects().length > 0')
        self.request('POST', self.path(f'/element/{self.element(selector)}/click'), {})

    def fill(self, selector, value):
        self.wait(f'document.querySelector({json.dumps(selector)}).getClientRects().length > 0')
        element = self.element(selector)
        self.request('POST', self.path(f'/element/{element}/clear'), {})
        self.request('POST', self.path(f'/element/{element}/value'), {'text': value})

    def wait(self, expression, seconds=20):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if self.execute(f'return ({expression})'):
                return
            time.sleep(0.1)
        raise AssertionError(f'Timed out: {expression}')

    def screenshot(self, path):
        time.sleep(0.25)
        path.parent.mkdir(parents=True, exist_ok=True)
        data = self.request('GET', self.path('/screenshot'))
        path.write_bytes(base64.b64decode(data))

    def close(self):
        if self.session:
            try:
                try:
                    self.ipc('stop_client')
                finally:
                    self.request('DELETE', self.path(''))
            finally:
                self.session = None


def available_port():
    with socket.socket() as connection:
        connection.bind(('127.0.0.1', 0))
        return connection.getsockname()[1]


def terminate_client(executable, address):
    client = executable.with_name('mako-client').resolve()
    matches = []
    for entry in Path('/proc').iterdir():
        if not entry.name.isdecimal():
            continue
        try:
            if (entry / 'exe').resolve() != client:
                continue
            arguments = (entry / 'cmdline').read_bytes().split(b'\0')
            if b'--connect' in arguments and address.encode() in arguments:
                matches.append(int(entry.name))
        except (OSError, RuntimeError):
            continue
    assert len(matches) == 1, f'Expected one client for fixture address, found {len(matches)}'
    os.kill(matches[0], signal.SIGTERM)


def run(args):
    executable = args.executable.resolve()
    if not executable.is_file() or not shutil.which('tauri-driver'):
        raise RuntimeError('Build mako-launcher and mako-client, and install tauri-driver first.')
    server = TestServer()
    port, native_port = available_port(), available_port()
    driver = Driver(port)
    with temporary_profile() as directory:
        env = {**os.environ, 'GDK_BACKEND': args.backend, 'RUST_LOG': 'warn,mako_client=info',
               'XDG_CONFIG_HOME': f'{directory}/config', 'XDG_DATA_HOME': f'{directory}/data',
               'XDG_CACHE_HOME': f'{directory}/cache'}
        env.pop('MAKO_CLIENT_PATH', None)
        if args.backend == 'x11':
            env.pop('WAYLAND_DISPLAY', None)
            env.pop('WAYLAND_SOCKET', None)
        with open(f'{directory}/webdriver.log', 'w+') as log:
            process = subprocess.Popen(['tauri-driver', '--port', str(port), '--native-port', str(native_port)], env=env, stdout=log, stderr=log)
            try:
                for _ in range(100):
                    try:
                        with urllib.request.urlopen(f'http://127.0.0.1:{native_port}/status', timeout=1) as response:
                            assert response.status == 200
                        driver.request('GET', '/status')
                        break
                    except (OSError, RuntimeError):
                        time.sleep(0.1)
                else:
                    raise RuntimeError('Native WebDriver did not become ready')
                driver.start(executable)
                initial = driver.ipc('get_state')['ok']
                assert initial['client_available']
                assert initial['update']['enabled'] is False and initial['preferences']['auto_update'] is True
                assert driver.execute("return document.querySelector('#update-section').hidden && document.querySelector('#update-pill').hidden")
                assert not driver.execute("return document.querySelector('#launch').disabled")
                assert not driver.execute("return document.documentElement.scrollWidth > innerWidth")
                driver.screenshot(args.screenshots / 'play.png')
                driver.click('#whats-new')
                driver.wait("document.querySelector('#build-dialog').open")
                driver.screenshot(args.screenshots / 'build-notes.png')
                driver.click('#build-done')
                driver.click('.settings-nav')
                driver.wait("document.querySelector('.settings-nav').getAttribute('aria-current') === 'page'")
                driver.fill('#player-name', 'LauncherTest')
                driver.click('#checker')
                driver.click('#save-settings')
                driver.wait("document.querySelector('#settings-feedback').textContent.startsWith('Saved.')")
                driver.screenshot(args.screenshots / 'settings.png')
                preferences = driver.ipc('get_state')['ok']['preferences']
                assert preferences['player_name'] == 'LauncherTest' and preferences['checker'] and preferences['auto_update']
                assert not driver.execute("return document.querySelector('#add-server').disabled")
                invalid = {**preferences, 'player_name': '--bad name'}
                assert 'error' in driver.ipc('save_preferences', {'preferences': invalid})
                driver.click('nav [data-page="servers"]')
                driver.click('#add-server')
                driver.fill('#server-name', 'QA server')
                driver.fill('#server-address', 'localhost:0')
                driver.click('#save-server')
                driver.wait("document.querySelector('#server-error').textContent.includes('65535')")
                driver.fill('#server-address', f'127.0.0.1:{server.port}')
                driver.click('#save-server')
                driver.wait("!document.querySelector('#server-dialog').open")
                assert len(driver.ipc('get_state')['ok']['preferences']['servers']) == 2
                driver.click('.server-card:nth-child(2) .edit-server')
                driver.fill('#server-name', 'Launcher integration server')
                driver.click('#save-server')
                driver.wait("!document.querySelector('#server-dialog').open")
                driver.screenshot(args.screenshots / 'servers.png')
                if args.backend == 'wayland':
                    driver.click('nav [data-page="play"]')
                    driver.click('.quick-server:nth-child(2) .quick-join')
                else:
                    driver.click('.server-card:nth-child(2) .join-server')
                assert server.movement.wait(20), server.errors
                assert server.username == 'LauncherTest'
                assert driver.ipc('get_state')['ok']['session']['running']
                assert 'error' in driver.ipc('launch_client', {'target': {'mode': 'demo'}})
                server.disconnect.set()
                driver.click('nav [data-page="play"]')
                for _ in range(100):
                    if 'Launcher smoke test disconnect' in driver.ipc('read_client_log')['ok']:
                        break
                    time.sleep(0.1)
                else:
                    raise AssertionError('Client did not log the fixture disconnect')
                driver.click('#view-log')
                driver.wait("document.querySelector('#client-log').textContent.includes('Launcher smoke test disconnect')")
                driver.screenshot(args.screenshots / 'client-log.png')
                assert driver.ipc('get_state')['ok']['session']['running'], 'Disconnect should return to the in-game menu'
                driver.click('#close-log')
                terminate_client(executable, f'127.0.0.1:{server.port}')
                driver.wait("document.querySelector('#session-dot').classList.contains('error')")
                assert driver.ipc('get_state')['ok']['session']['failed']
                driver.screenshot(args.screenshots / 'unexpected-exit.png')
                driver.execute("document.querySelector('#destination').value = 'demo'")
                driver.click('#launch')
                driver.wait("!document.querySelector('#stop').hidden")
                time.sleep(1)
                driver.click('#stop')
                driver.wait("document.querySelector('#stop').hidden")
                assert not driver.ipc('get_state')['ok']['session']['running']
                driver.click('nav [data-page="servers"]')
                driver.click('.server-card:nth-child(2) .remove-server')
                driver.click('#confirm-delete')
                driver.wait("!document.querySelector('#delete-dialog').open")
                driver.close()
                driver.start(executable)
                persisted = driver.ipc('get_state')['ok']['preferences']
                assert persisted['player_name'] == 'LauncherTest' and persisted['checker']
                assert len(persisted['servers']) == 1
                assert not server.errors, server.errors
                print(f'Launcher {args.backend}: UI, validation, persistence/restart, offline server login/movement, exit/log reporting, duplicate prevention, main-menu launch/stop passed.')
            except Exception:
                if driver.session:
                    driver.screenshot(args.screenshots / 'failure.png')
                    print(driver.execute("return {dialog:document.querySelector('#server-dialog').open,notice:document.querySelector('#notice').textContent,page:document.querySelector('section.page:not([hidden])').id}"))
                log.seek(0)
                print(log.read()[-5000:])
                raise
            finally:
                try:
                    driver.close()
                finally:
                    try:
                        process.terminate()
                        try:
                            process.wait(timeout=10)
                        except subprocess.TimeoutExpired:
                            process.kill()
                            process.wait()
                    finally:
                        server.close()


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--backend', choices=['x11', 'wayland'], default='x11')
    parser.add_argument('--executable', type=Path, default=ROOT / 'target/debug/mako-launcher')
    parser.add_argument('--screenshots', type=Path, default=ROOT / '.local/launcher-qa')
    run(parser.parse_args())
