#!/usr/bin/env python3
"""Exercise the actual workflow bootstrap commands with an isolated apt stub.

No package manager, network, container or system configuration is modified.
"""
import os
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def bootstrap(path):
    # The bootstrap precedes checkout, so it intentionally stays inline in YAML.
    text = path.read_text()
    line = re.search(r'^      - name: Builder prerequisites\n        run: (.*)$', text, re.M)
    assert line, path
    if line[1] != '|':
        return line[1]
    lines = []
    for item in text[line.end():].splitlines():
        if not item.strip():
            continue
        if not item.startswith('          '):
            break
        lines.append(item[10:])
    return '\n'.join(lines)


def main():
    for name in ['ci.yml', 'release.yml']:
        command = bootstrap(ROOT / '.github/workflows' / name)
        for failure, permanent, expected in [
            ('none', False, ['update', 'install']),
            ('update', False, ['update', 'update', 'install']),
            ('update', True, ['update'] * 3),
            ('install', False, ['update', 'install'] * 2),
            ('install', True, ['update', 'install'] * 3),
        ]:
            with tempfile.TemporaryDirectory(prefix='waywr-apt-fixture-') as directory:
                root = Path(directory)
                apt = root / 'apt-get'
                apt.write_text('''#!/bin/sh
printf '%s\\n' "$*" >> "$APT_FIXTURE_LOG"
case " $* " in
 *" $APT_FIXTURE_FAILURE "*)
  if [ "$APT_FIXTURE_PERMANENT" = 1 ] || [ ! -e "$APT_FIXTURE_MARKER" ]; then
   : > "$APT_FIXTURE_MARKER"
   exit 100
  fi;;
esac
''')
                apt.chmod(0o700)
                (root / 'sleep').write_text('#!/bin/sh\nexit 0\n')
                (root / 'sleep').chmod(0o700)
                env = {'PATH': str(root) + ':' + os.environ['PATH'],
                       'APT_FIXTURE_LOG': str(root / 'calls'), 'APT_FIXTURE_MARKER': str(root / 'failed'),
                       'APT_FIXTURE_FAILURE': failure, 'APT_FIXTURE_PERMANENT': str(int(permanent))}
                result = subprocess.run(['sh', '-e', '-c', command], env=env, capture_output=True, text=True, timeout=5)
                calls = (root / 'calls').read_text().splitlines()
                operations = ['install' if 'install' in call.split() else 'update' for call in calls]
                assert operations == expected, f'{name}: {failure} failure: expected {expected}, got {operations}'
                assert (result.returncode != 0) == permanent, f'{name}: unexpected exit {result.returncode}'
                assert all('Error-Mode=any' in call for call in calls if 'update' in call.split())
    print('PR and release builders: fresh indexes before each install, bounded retries, failures propagated')



if __name__ == '__main__':
    main()
