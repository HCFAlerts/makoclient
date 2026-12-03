#!/usr/bin/env python3
"""Add one signed update artifact to latest.json in a release folder.

Run once per platform; entries from earlier runs for the same version are kept.
The signature is read from <artifact>.sig. With --files, the signed per-file list
(<files>.sig) is linked for delta updates. No key material is read or written here.
"""
import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import sys
from urllib.parse import urlsplit, urlunsplit


def base_url(endpoint):
    parts = urlsplit(endpoint)
    if parts.scheme != 'https':
        raise SystemExit('The update endpoint must use https.')
    directory = parts.path.rsplit('/', 1)[0]
    return urlunsplit((parts.scheme, parts.netloc, directory, '', '')).rstrip('/')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--version', required=True)
    parser.add_argument('--endpoint', required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--artifact', type=Path, required=True)
    parser.add_argument('--platform', action='append', required=True)
    parser.add_argument('--files', type=Path)
    parser.add_argument('--notes', default='')
    parser.add_argument('--url', help='artifact URL (default: <endpoint folder>/<version>/<file>)')
    parser.add_argument('--name', default='latest.json', help='manifest file name in --out')
    args = parser.parse_args()

    signature_path = args.artifact.with_name(args.artifact.name + '.sig')
    if not args.artifact.is_file() or not signature_path.is_file():
        raise SystemExit(f'Missing {args.artifact.name} or its .sig file.')
    signature = signature_path.read_text().strip()
    url = args.url or f'{base_url(args.endpoint)}/{args.version}/{args.artifact.name}'
    if not url.startswith('https://'):
        raise SystemExit('The artifact URL must use https.')
    files = None
    if args.files:
        files_signature = args.files.with_name(args.files.name + '.sig')
        if not args.files.is_file() or not files_signature.is_file():
            raise SystemExit(f'Missing {args.files.name} or its .sig file.')
        files = {
            'signature': files_signature.read_text().strip(),
            'url': f'{base_url(args.endpoint)}/{args.version}/{args.files.name}',
        }

    manifest_path = args.out / args.name
    manifest = {}
    if manifest_path.is_file():
        manifest = json.loads(manifest_path.read_text())
        if manifest.get('version') != args.version:
            manifest = {}
    manifest['version'] = args.version
    manifest['notes'] = args.notes or manifest.get('notes', '')
    manifest['pub_date'] = datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
    platforms = manifest.setdefault('platforms', {})
    for platform in args.platform:
        platforms[platform] = {'signature': signature, 'url': url}
        if files:
            platforms[platform]['files'] = files
    args.out.mkdir(parents=True, exist_ok=True)
    manifest_path.write_text(json.dumps(manifest, indent=2) + '\n')
    print(f'{args.name} lists {sorted(platforms)} for version {args.version}', file=sys.stderr)


if __name__ == '__main__':
    main()
