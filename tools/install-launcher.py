#!/usr/bin/env python3
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent.parent
APP_ID = 'eu.makomc.launcher'
DEV_UPDATE_VARIABLES = ['MAKO_UPDATE_ENDPOINT', 'MAKO_UPDATE_PUBKEY', 'TAURI_SIGNING_PRIVATE_KEY']


def desktop_value(value):
    return str(value).replace('\\', '\\\\').replace('\n', '\\n').replace('\r', '\\r').replace('\t', '\\t')


def exec_value(path):
    value = str(path)
    if '=' in value or any(ord(character) < 32 for character in value):
        raise ValueError('The install path cannot contain control characters or an equals sign.')
    value = value.replace('%', '%%')
    quoted = '"' + ''.join('\\' + character if character in '\\"$`' else character for character in value) + '"'
    return desktop_value(quoted)


def install_binary(source, destination):
    descriptor, temporary = tempfile.mkstemp(prefix=f'.{destination.name}-', dir=destination.parent)
    os.close(descriptor)
    temporary = Path(temporary)
    try:
        subprocess.run(['install', '--strip', '--mode=755', str(source), str(temporary)], check=True)
        temporary.replace(destination)
    finally:
        temporary.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description='Build and install Mako Launcher in the current Linux user account.')
    parser.add_argument('--release', action='store_true', help='build optimized release binaries instead of the development build')
    parser.add_argument('--dev', action='store_true', help='install the Dev build (plays offline without sign-in, updater off) next to the normal app')
    parser.add_argument('--minecraft-dir', type=Path, help='use a specific local Minecraft installation for game assets')
    args = parser.parse_args()
    if not sys.platform.startswith('linux'):
        parser.error('This installer is for Linux desktops.')
    for command in ['cargo', 'install', 'strip']:
        if not shutil.which(command):
            parser.error(f'Required command not found: {command}')

    data = Path(os.environ.get('XDG_DATA_HOME') or Path.home() / '.local/share')
    if not data.is_absolute():
        parser.error('XDG_DATA_HOME must be an absolute path.')
    app_id = f'{APP_ID}.dev' if args.dev else APP_ID
    app_name = 'Mako Launcher Dev' if args.dev else 'Mako Launcher'
    directory = Path.home() / ('.local/lib/mako-client-dev' if args.dev else '.local/lib/mako-client')
    executable = directory / 'mako-launcher'
    command = exec_value(executable)
    if args.minecraft_dir:
        minecraft_dir = args.minecraft_dir.expanduser().resolve()
        if not (minecraft_dir / 'versions/1.8.9/1.8.9.jar').is_file():
            parser.error('The Minecraft directory must contain versions/1.8.9/1.8.9.jar.')
        command = f'env MAKO_MINECRAFT_DIR={exec_value(minecraft_dir)} {command}'
    build = ['cargo', 'build', '-p', 'mako-client', '-p', 'mako-launcher']
    if args.release:
        build.append('--release')
    environment = os.environ.copy()
    if args.dev:
        build += ['--features', 'mako-client/dev,mako-launcher/dev']
        config = json.loads((ROOT / 'crates/mako-launcher/tauri.conf.json').read_text(encoding='utf-8'))
        windows = [{**window, 'title': app_name} for window in config['app']['windows']]
        environment['TAURI_CONFIG'] = json.dumps({'productName': app_name, 'identifier': app_id, 'app': {'windows': windows}})
        for variable in DEV_UPDATE_VARIABLES:
            environment.pop(variable, None)
    subprocess.run(build, cwd=ROOT, env=environment, check=True)
    metadata = json_metadata()
    binaries = Path(metadata['target_directory']) / ('release' if args.release else 'debug')
    directory.mkdir(parents=True, exist_ok=True)
    for name in ['mako-client', 'mako-launcher']:
        install_binary(binaries / name, directory / name)

    icons = data / 'icons/hicolor/256x256/apps'
    applications = data / 'applications'
    icons.mkdir(parents=True, exist_ok=True)
    applications.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / 'crates/mako-launcher/icons/icon.png', icons / f'{app_id}.png')
    desktop = applications / f'{app_id}.desktop'
    desktop.write_text(
        '[Desktop Entry]\n'
        'Type=Application\n'
        f'Name={app_name}\n'
        'Comment=Launch Mako Launcher for Minecraft: Java Edition\n'
        f'Exec={command}\n'
        f'TryExec={desktop_value(executable)}\n'
        f'Icon={app_id}\n'
        'Terminal=false\n'
        'Categories=Game;\n'
        'Keywords=Mako;Minecraft;Launcher;PvP;\n'
        'StartupNotify=true\n', encoding='utf-8',
    )
    desktop.chmod(0o644)
    if shutil.which('desktop-file-validate'):
        subprocess.run(['desktop-file-validate', str(desktop)], check=True)
    if shutil.which('update-desktop-database'):
        subprocess.run(['update-desktop-database', str(applications)], check=False)
    if shutil.which('gtk-update-icon-cache'):
        subprocess.run(['gtk-update-icon-cache', '--force', '--ignore-theme-index', str(data / 'icons/hicolor')], check=False)
    print(f'Installed {app_name}: {executable}')
    print(f'Desktop entry: {desktop}')
    print(f'Open GNOME Activities and search for {app_name}.')


def json_metadata():
    result = subprocess.run(['cargo', 'metadata', '--no-deps', '--format-version', '1'], cwd=ROOT, capture_output=True, text=True, check=True)
    return json.loads(result.stdout)


if __name__ == '__main__':
    main()
