#!/usr/bin/env python3
"""List interventions still open for a seat; exit 1 if there are any.

Usage: check.py SEAT   (claude, chatgpt, seat-a, seat-b or swarm)
An intervention file starts with header lines `key: value` (see README.md). It is open for a
seat when `status:` is `open` and `to:` names the seat, `both` (any exchange seat) or `swarm`
(every reader). The autonomous seats seat-a and seat-b also read `claude`-addressed items, since
they continue the Claude seat's side. Run it after `git fetch` on current origin/master, before publishing a reply.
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
    import re
    if len(sys.argv) != 2 or not re.fullmatch(r'[a-z][a-z0-9-]*', sys.argv[1]):
        print(__doc__.strip().splitlines()[2], file=sys.stderr)
        return 2
    seat = sys.argv[1]
    here = pathlib.Path(__file__).resolve().parent
    open_items = []
    for path in sorted(here.glob('20*.md')):
        f = header(path)
        to = {t.strip() for t in f.get('to', '').split(',')}
        addressed = (seat in to or 'swarm' in to or ('both' in to and seat != 'swarm')
                     or (seat.startswith('seat-') and ('claude' in to or 'seats' in to)))
        if addressed and f.get('status', '').split()[:1] == ['open']:
            open_items.append((path.name, f.get('kind', '?'), f.get('concerns', '?')))
    for name, kind, concerns in open_items:
        print(f'{name}\t{kind}\t{concerns}')
    if not open_items:
        print(f'no open interventions for {seat}')
    return 1 if open_items else 0


if __name__ == '__main__':
    sys.exit(main())
