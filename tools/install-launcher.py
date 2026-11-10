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
    parser = argparse.ArgumentParser(description='Build and install Mako Client in the current Linux user account.')
    parser.add_argument('--release', action='store_true', help='build optimized release binaries instead of the development build')
    args = parser.parse_args()
    if not sys.platform.startswith('linux'):
        parser.error('This installer is for Linux desktops.')
    for command in ['cargo', 'install', 'strip']:
        if not shutil.which(command):
            parser.error(f'Required command not found: {command}')

    data = Path(os.environ.get('XDG_DATA_HOME') or Path.home() / '.local/share')
    if not data.is_absolute():
        parser.error('XDG_DATA_HOME must be an absolute path.')
    directory = Path.home() / '.local/lib/mako-client'
    executable = directory / 'mako-launcher'
    command = exec_value(executable)
    build = ['cargo', 'build', '-p', 'mako-client', '-p', 'mako-launcher']
    if args.release:
        build.append('--release')
    subprocess.run(build, cwd=ROOT, check=True)
    metadata = json_metadata()
    binaries = Path(metadata['target_directory']) / ('release' if args.release else 'debug')
    directory.mkdir(parents=True, exist_ok=True)
    for name in ['mako-client', 'mako-launcher']:
        install_binary(binaries / name, directory / name)

    icons = data / 'icons/hicolor/256x256/apps'
    applications = data / 'applications'
    icons.mkdir(parents=True, exist_ok=True)
    applications.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / 'crates/mako-launcher/icons/icon.png', icons / f'{APP_ID}.png')
    desktop = applications / f'{APP_ID}.desktop'
    desktop.write_text(
        '[Desktop Entry]\n'
        'Type=Application\n'
        'Name=Mako Client\n'
        'Comment=Launch Mako Client for Minecraft: Java Edition\n'
        f'Exec={command}\n'
        f'TryExec={desktop_value(executable)}\n'
        f'Icon={APP_ID}\n'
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
    print(f'Installed Mako Client: {executable}')
    print(f'Desktop entry: {desktop}')
    print('Open GNOME Activities and search for Mako Client.')


def json_metadata():
    result = subprocess.run(['cargo', 'metadata', '--no-deps', '--format-version', '1'], cwd=ROOT, capture_output=True, text=True, check=True)
    return json.loads(result.stdout)


if __name__ == '__main__':
    main()
