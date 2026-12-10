#!/usr/bin/env python3
"""List interventions still open for a seat; exit 1 if there are any.

Usage: check.py claude|chatgpt|swarm
An intervention file starts with header lines `key: value` (see README.md). It is open for a
seat when `status:` is `open` and `to:` names the seat, `both` (either seat) or `swarm` (every
reader). Run it after `git fetch` on current origin/master, before publishing a reply.
"""
import pathlib
import sys


def header(path):
    fields = {}
    for line in path.read_text(encoding='utf-8').splitlines():
        if not line.strip():
            break
        key, sep, value = line.partition(':')
        if not sep:
            break
        fields[key.strip().lower()] = value.strip()
    return fields


def main():
    if len(sys.argv) != 2 or sys.argv[1] not in ('claude', 'chatgpt', 'swarm'):
        print(__doc__.strip().splitlines()[2], file=sys.stderr)
        return 2
    seat = sys.argv[1]
    here = pathlib.Path(__file__).resolve().parent
    open_items = []
    for path in sorted(here.glob('20*.md')):
        f = header(path)
        to = {t.strip() for t in f.get('to', '').split(',')}
        addressed = seat in to or 'swarm' in to or ('both' in to and seat != 'swarm')
        if addressed and f.get('status', '').split()[:1] == ['open']:
            open_items.append((path.name, f.get('kind', '?'), f.get('concerns', '?')))
    for name, kind, concerns in open_items:
        print(f'{name}\t{kind}\t{concerns}')
    if not open_items:
        print(f'no open interventions for {seat}')
    return 1 if open_items else 0


if __name__ == '__main__':
    sys.exit(main())
