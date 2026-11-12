#!/usr/bin/env python3
"""End-to-end update test on Linux with throwaway keys and a local http server.

Builds AppImage A (0.1.0) and B (0.1.1) with tools/package-launcher-linux.sh, runs A and
checks that bad updates are rejected and a good one replaces A with B.
Needs cargo-tauri, xdotool and gamescope. The script re-runs itself inside `gamescope --backend headless` and a private D-Bus session
(the single-instance check would otherwise hand over to a launcher the founder has open)
and sends keys only to that isolated display, never to the desktop session.
The test window is focused and "Restart to update" is reached with the keyboard, because the
WebDriver route does not work with the AppImage. Nothing leaves 127.0.0.1.
"""
import argparse
import hashlib
import http.server
import json
import os
from pathlib import Path
import shutil
import signal
import sys
import subprocess
import tempfile
import threading
import time
import urllib.parse
import platform as py_platform

ROOT = Path(__file__).resolve().parent.parent

def linux_platform():
    machine = py_platform.machine()
    if machine in ('aarch64', 'arm64'):
        return 'linux-aarch64'
    if machine == 'x86_64':
        return 'linux-x86_64'
    raise SystemExit(f'Unsupported Linux architecture: {machine}')


VERSION_A, VERSION_B = '0.1.0', '0.1.1'
ISOLATED = 'MAKO_UPDATE_TEST_ISOLATED'
OUTER_DISPLAY = 'MAKO_UPDATE_TEST_OUTER_DISPLAY'
OUTER_BUS = 'MAKO_UPDATE_TEST_OUTER_BUS'


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def run(command, **kwargs):
    subprocess.run(command, check=True, **kwargs)


def generate_key(directory, name):
    key = directory / name
    run(['cargo', 'tauri', 'signer', 'generate', '--ci', '--password', '', '-w', str(key)],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return key, (directory / f'{name}.pub').read_text().strip()


class Served:
    def __init__(self, directory):
        self.directory = directory
        self.requests = []
        served = self

        class Handler(http.server.SimpleHTTPRequestHandler):
            def __init__(self, *a, **k):
                super().__init__(*a, directory=str(directory), **k)

            def do_GET(self):
                served.requests.append((self.path, dict(self.headers)))
                super().do_GET()

            def log_message(self, *a):
                pass

        self.server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()

    def close(self):
        self.server.shutdown()
        self.server.server_close()


def build(version, env, tmp):
    extra = tmp / f'extra-{version}.json'
    extra.write_text(json.dumps({
        'version': version,
        'plugins': {'updater': {'dangerousInsecureTransportProtocol': True}},
    }))
    run([str(ROOT / 'tools' / 'package-launcher-linux.sh'), '--config-extra', str(extra), '--skip-manifest'],
        env=env, cwd=ROOT)
    out = ROOT / '.local' / 'release' / version
    name = f'MakoClient-{version}-{linux_platform()}.AppImage'
    return out / name, out / name, out / f'{name}.sig'


def write_manifest(directory, version, url, signature):
    platform = {'signature': signature, 'url': url}
    (directory / 'latest.json').write_text(json.dumps({
        'version': version, 'notes': 'test', 'pub_date': '2026-11-10T00:00:00Z',
        'platforms': {linux_platform(): platform, f'{linux_platform()}-appimage': platform},
    }))


def processes_of(appimage):
    found = []
    for entry in Path('/proc').iterdir():
        if not entry.name.isdecimal():
            continue
        try:
            if f'APPIMAGE={appimage}'.encode() in (entry / 'environ').read_bytes().split(b'\0'):
                found.append(int(entry.name))
        except OSError:
            continue
    return found


def window_of(pids):
    for pid in pids:
        found = subprocess.run(['xdotool', 'search', '--pid', str(pid)], capture_output=True, text=True).stdout.split()
        if found:
            return found[-1]
    return None


def press_restart(appimage):
    """Runs only on the isolated gamescope display. Focus our own window and press Tab five times then Return: the update pill in the top bar.
    Brand, Play, Servers, Settings, pill. Without a ready update the fifth stop is the player chip."""
    window = None
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline and window is None:
        window = window_of(processes_of(appimage))
        time.sleep(0.5)
    assert window, 'No launcher window found'
    subprocess.run(['xdotool', 'windowfocus', '--sync', window], check=True)
    time.sleep(1)
    focused = subprocess.run(['xdotool', 'getwindowfocus'], capture_output=True, text=True).stdout.strip()
    assert focused == window, 'Could not focus the test window; refusing to send keys'
    subprocess.run(['xdotool', 'key', '--delay', '150', 'Tab', 'Tab', 'Tab', 'Tab', 'Tab', 'Return'], check=True)


def stop(appimage):
    for pid in processes_of(appimage):
        try:
            os.kill(pid, signal.SIGTERM)
        except OSError:
            pass
    deadline = time.monotonic() + 10
    while processes_of(appimage) and time.monotonic() < deadline:
        time.sleep(0.2)


def seen(served, needle):
    return any(needle in path for path, _ in list(served.requests))


def wait_for(condition, seconds, what):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if condition():
            return
        time.sleep(0.3)
    raise AssertionError(f'Timed out: {what}')


def scenario(name, appimage, served, env, original, downloads):
    served.requests.clear()
    process = subprocess.Popen([str(appimage)], env=env, stdout=open(appimage.parent / 'app.log', 'ab'), stderr=subprocess.STDOUT)
    try:
        wait_for(lambda: seen(served, 'latest.json'), 40, f'{name}: manifest request')
        assert any('current_version=' + VERSION_A in path for path, _ in served.requests)
        if downloads:
            wait_for(lambda: seen(served, 'b.AppImage'), 30, f'{name}: payload download')
        time.sleep(6)
        assert (not downloads) or seen(served, 'b.AppImage')
        assert downloads or not seen(served, 'b.AppImage'), f'{name}: payload was fetched'
        press_restart(appimage)
        time.sleep(8)
        assert processes_of(appimage), f'{name}: launcher is gone'
        assert sha256(appimage) == original, f'{name}: installed file changed'
        assert not seen(served, 'current_version=' + VERSION_B), f'{name}: version B started'
    finally:
        stop(appimage)
    process.wait(timeout=10)
    print(f'{name}: rejected, A kept running, installed file unchanged')


def main():
    argparse.ArgumentParser(description=__doc__).parse_args()
    if not shutil.which('xdotool') or not shutil.which('gamescope'):
        raise SystemExit('Needs xdotool and gamescope.')
    if os.environ.get(ISOLATED) != '1':
        env = {**os.environ, ISOLATED: '1', OUTER_DISPLAY: os.environ.get('DISPLAY', ''),
               OUTER_BUS: os.environ.get('DBUS_SESSION_BUS_ADDRESS', '')}
        os.execvpe('gamescope', ['gamescope', '--backend', 'headless', '-W', '1280', '-H', '720', '--',
                                 'dbus-run-session', '--', sys.executable, str(Path(__file__).resolve())], env)
    bus = os.environ.get('DBUS_SESSION_BUS_ADDRESS')
    if bus == os.environ.get(OUTER_BUS) or not os.environ.get('DISPLAY') or os.environ['DISPLAY'] == os.environ.get(OUTER_DISPLAY):
        raise SystemExit('Refusing to run: no isolated display and session bus. Keys are never sent to the desktop session.')
    tmp = Path(tempfile.mkdtemp(prefix='mako-update-test-'))
    served = None
    appimage = None
    try:
        key, pubkey = generate_key(tmp, 'good.key')
        other_key, _ = generate_key(tmp, 'other.key')
        site = tmp / 'site'
        site.mkdir()
        served = Served(site)
        endpoint = f'http://127.0.0.1:{served.port}/latest.json?target={{{{target}}}}&arch={{{{arch}}}}&current_version={{{{current_version}}}}'
        env = {**os.environ, 'MAKO_UPDATE_ENDPOINT': endpoint, 'MAKO_UPDATE_PUBKEY': pubkey,
               'TAURI_SIGNING_PRIVATE_KEY': str(key), 'TAURI_SIGNING_PRIVATE_KEY_PASSWORD': ''}
        a_image, _, _ = build(VERSION_A, env, tmp)
        b_image, _, b_sig = build(VERSION_B, env, tmp)

        appimage = tmp / 'app' / 'MakoClient.AppImage'
        appimage.parent.mkdir()
        shutil.copy(a_image, appimage)
        appimage.chmod(0o755)
        original = sha256(appimage)
        assert original != sha256(b_image)
        good_signature = b_sig.read_text().strip()

        signed_copy = tmp / 'other.AppImage'
        shutil.copy(b_image, signed_copy)
        run(['cargo', 'tauri', 'signer', 'sign', '--password', '', '--private-key-path', str(other_key), str(signed_copy)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        wrong_signature = Path(f'{signed_copy}.sig').read_text().strip()
        assert wrong_signature != good_signature
        url = f'http://127.0.0.1:{served.port}/b.AppImage'

        profile = tmp / 'profile'
        run_env = {**os.environ, 'GDK_BACKEND': 'x11', 'XDG_CONFIG_HOME': f'{profile}/config', 'XDG_DATA_HOME': f'{profile}/data',
                   'XDG_CACHE_HOME': f'{profile}/cache'}
        shutil.copy(b_image, site / 'b.AppImage')

        write_manifest(site, '0.0.9', url, good_signature)
        scenario('downgrade offer (0.0.9)', appimage, served, run_env, original, downloads=False)

        write_manifest(site, '9.9.9', url, good_signature)
        scenario('announced version differs from signed version', appimage, served, run_env, original, downloads=True)

        write_manifest(site, VERSION_B, url, wrong_signature)
        scenario('signature made with another key', appimage, served, run_env, original, downloads=True)

        tampered = bytearray(b_image.read_bytes())
        tampered[len(tampered) // 2] ^= 0xFF
        (site / 'b.AppImage').write_bytes(tampered)
        write_manifest(site, VERSION_B, url, good_signature)
        scenario('tampered payload', appimage, served, run_env, original, downloads=True)

        shutil.copy(b_image, site / 'b.AppImage')
        served.requests.clear()
        process = subprocess.Popen([str(appimage)], env=run_env, stdout=open(appimage.parent / 'app.log', 'ab'), stderr=subprocess.STDOUT)
        wait_for(lambda: seen(served, 'b.AppImage'), 40, 'valid update download')
        time.sleep(6)
        assert sha256(appimage) == original, 'Download must not touch the installed file'
        press_restart(appimage)
        wait_for(lambda: seen(served, 'current_version=' + VERSION_B), 60, 'version B contacting the server')
        wait_for(lambda: sha256(appimage) == sha256(b_image), 10, 'AppImage replaced by B')
        print('valid update: downloaded, verified, installed on restart; B started')
        stop(appimage)
        process.wait(timeout=10)

        for path, headers in served.requests:
            query = urllib.parse.parse_qs(urllib.parse.urlsplit(path).query)
            if 'latest.json' in path:
                assert set(query) == {'target', 'arch', 'current_version'}, path
            assert not {'cookie', 'authorization'} & {name.lower() for name in headers}, headers
        print('manifest requests carry only target, arch and current_version')
    except BaseException:
        if appimage and (appimage.parent / 'app.log').exists():
            print((appimage.parent / 'app.log').read_text(errors='replace')[-3000:])
        raise
    finally:
        if appimage:
            stop(appimage)
        if served:
            served.close()
        shutil.rmtree(tmp, ignore_errors=True)
    print('PASS')


if __name__ == '__main__':
    main()
