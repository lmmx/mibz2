#!/usr/bin/env python3
"""List interventions still open for a seat; exit 1 if there are any.

Usage: check.py SEAT   (claude, chatgpt, seat-a, seat-b, seat-c or swarm)
An intervention file starts with header lines `key: value` (see README.md). It is open for a
seat when `status:` is `open` and `to:` names the seat (alone or in a comma list), `both` (the
legacy pair seat-a and seat-b, and the paused chat seats), `all` / `seats` (every exchange seat)
or `swarm` (every reader). seat-a and seat-b also read `claude`-addressed items, since they
continue the Claude seat's side; seat-c (three-way mode) does not inherit legacy addressing.
This is the status-line view. For broadcasts relay.py is authoritative: an intervention to several
seats added after the relay's three-way activation stays pending for each seat until that seat acknowledges
it (`relay.py inbox --seat <seat>`). Run it after `git fetch` on current origin/master.
"""

import pathlib
import sys


def header(path):
    fields = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            break
        key, sep, value = line.partition(":")
        if not sep:
            break
        fields[key.strip().lower()] = value.strip()
    return fields


def main():
    import re

    if len(sys.argv) != 2 or not re.fullmatch(r"[a-z][a-z0-9-]*", sys.argv[1]):
        print(__doc__.strip().splitlines()[2], file=sys.stderr)
        return 2
    seat = sys.argv[1]
    here = pathlib.Path(__file__).resolve().parent
    open_items = []
    for path in sorted(here.glob("20*.md")):
        f = header(path)
        to = {t.strip() for t in re.split(r"[,+\s]+", f.get("to", "")) if t.strip()}
        legacy = seat in ("seat-a", "seat-b", "claude", "chatgpt")
        addressed = (
            seat in to
            or "swarm" in to
            or ("both" in to and legacy)
            or (seat.startswith("seat-") and ("all" in to or "seats" in to))
            or (seat in ("seat-a", "seat-b") and "claude" in to)
        )
        if addressed and f.get("status", "").split()[:1] == ["open"]:
            open_items.append((path.name, f.get("kind", "?"), f.get("concerns", "?")))
    for name, kind, concerns in open_items:
        print(f"{name}\t{kind}\t{concerns}")
    if not open_items:
        print(f"no open interventions for {seat}")
    return 1 if open_items else 0


if __name__ == "__main__":
    sys.exit(main())
