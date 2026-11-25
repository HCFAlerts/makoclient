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
import subprocess
import tempfile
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


def terminate_client(executable, name):
    client = executable.with_name('mako-client').resolve()
    matches = []
    for entry in Path('/proc').iterdir():
        if not entry.name.isdecimal():
            continue
        try:
            if (entry / 'exe').resolve() != client:
                continue
            arguments = (entry / 'cmdline').read_bytes().split(b'\0')
            if b'--name' in arguments and name.encode() in arguments:
                matches.append(int(entry.name))
        except (OSError, RuntimeError):
            continue
    assert len(matches) == 1, f'Expected one client for player {name}, found {len(matches)}'
    os.kill(matches[0], signal.SIGTERM)


def run(args):
    executable = args.executable.resolve()
    if not executable.is_file() or not shutil.which('tauri-driver'):
        raise RuntimeError('Build mako-launcher and mako-client, and install tauri-driver first.')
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
        old = Path(directory, 'config', 'eu.makomc.launcher', 'preferences.json')
        old.parent.mkdir(parents=True)
        old.write_text(json.dumps({'player_name': 'OldProfile', 'servers': [
            {'name': 'Local test server', 'address': 'localhost:25570'}]}))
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
                assert initial['client_available'] and initial['warning'] is None
                assert initial['preferences']['player_name'] == 'OldProfile' and 'servers' not in initial['preferences']
                assert initial['preferences']['game_version'] == '1.8.9' and initial['preferences']['enabled_mods'] == []
                assert initial['update']['enabled'] is False and initial['preferences']['auto_update'] is True
                assert driver.execute("return document.querySelector('#update-section').hidden && !document.querySelector('#update-banner')")
                assert not driver.execute("return document.querySelector('#launch').disabled")
                assert not driver.execute("return document.documentElement.scrollWidth > innerWidth")
                assert driver.execute("return [...document.querySelectorAll('nav .nav-item')].map(b => b.dataset.page).join() === 'play,mods,servers,settings'")
                assert driver.execute("document.querySelector('#version-list [data-line=\"1.21\"]').click(); return document.querySelector('#game-version').dataset.value === '1.8.9' && document.querySelector('#version-exact [data-value=\"1.21.11\"]').getAttribute('aria-disabled') === 'true'")
                driver.screenshot(args.screenshots / 'play.png')
                driver.click('#whats-new')
                driver.wait("document.querySelector('#build-dialog').open")
                driver.screenshot(args.screenshots / 'build-notes.png')
                driver.click('#build-done')
                driver.click('nav [data-page="mods"]')
                driver.wait("!document.querySelector('#page-mods').hidden")
                assert driver.execute("return document.querySelector('#mods-heading').textContent === 'Mods are coming soon' && document.querySelector('#page-mods img[alt=Peakstone]').naturalWidth > 0")
                assert driver.execute("return !document.querySelector('#page-mods').querySelector('button, input, select')")
                driver.screenshot(args.screenshots / 'mods.png')
                driver.click('.settings-nav')
                driver.wait("document.querySelector('.settings-nav').getAttribute('aria-current') === 'page'")
                assert driver.execute("return document.querySelector('#checker-setting').hidden") == (not initial['account']['dev_build'])
                driver.fill('#player-name', 'LauncherTest')
                driver.click('#crash-reports')
                driver.wait("document.querySelector('#settings-feedback').textContent.startsWith('Saved.')")
                assert driver.execute("return !document.querySelector('#save-settings')")
                driver.screenshot(args.screenshots / 'settings.png')
                preferences = driver.ipc('get_state')['ok']['preferences']
                assert preferences['player_name'] == 'LauncherTest' and preferences['crash_reports'] != initial['preferences']['crash_reports'] and not preferences['checker'] and preferences['auto_update']
                for invalid in ({'player_name': '--bad name'}, {'game_version': '1.21.11'}, {'game_version': '--connect'},
                                {'enabled_mods': [{'source': 'builtin', 'id': 'keystrokes'}]}):
                    assert 'error' in driver.ipc('save_preferences', {'preferences': {**preferences, **invalid}}), invalid
                driver.click('nav [data-page="play"]')
                driver.click('#launch')
                driver.wait("!document.querySelector('#stop').hidden")
                assert driver.ipc('get_state')['ok']['session']['running']
                assert 'error' in driver.ipc('launch_client')
                time.sleep(2)
                driver.click('#view-log')
                driver.wait("document.querySelector('#log-dialog').open && document.querySelector('#client-log').textContent.length > 0")
                driver.screenshot(args.screenshots / 'client-log.png')
                driver.click('#close-log')
                terminate_client(executable, 'LauncherTest')
                driver.wait("document.querySelector('#launch-status').hidden && document.querySelector('#notice').classList.contains('error')")
                assert driver.ipc('get_state')['ok']['session']['failed']
                driver.screenshot(args.screenshots / 'unexpected-exit.png')
                driver.click('#launch')
                driver.wait("!document.querySelector('#stop').hidden")
                time.sleep(1)
                driver.click('#stop')
                driver.wait("document.querySelector('#stop').hidden")
                assert not driver.ipc('get_state')['ok']['session']['running']
                driver.close()
                driver.start(executable)
                persisted = driver.ipc('get_state')['ok']['preferences']
                assert persisted['player_name'] == 'LauncherTest' and 'vsync' not in persisted and persisted['game_version'] == '1.8.9'
                assert 'servers' not in old.read_text()
                print(f'Launcher {args.backend}: old preferences, version picker, Mods page, validation, persistence/restart, launch to main menu, duplicate prevention, log, unexpected exit and stop passed.')
            except Exception:
                if driver.session:
                    driver.screenshot(args.screenshots / 'failure.png')
                    print(driver.execute("return {notice:document.querySelector('#notice').textContent,page:document.querySelector('section.page:not([hidden])').id}"))
                log.seek(0)
                print(log.read()[-5000:])
                raise
            finally:
                try:
                    driver.close()
                finally:
                    process.terminate()
                    try:
                        process.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--backend', choices=['x11', 'wayland'], default='x11')
    parser.add_argument('--executable', type=Path, default=ROOT / 'target/debug/mako-launcher')
    parser.add_argument('--screenshots', type=Path, default=ROOT / '.local/launcher-qa')
    run(parser.parse_args())
