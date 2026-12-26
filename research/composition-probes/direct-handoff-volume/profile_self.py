#!/usr/bin/env python3
"""Locate differences in the self events of two or more wire profiles."""

import re
from collections import Counter, defaultdict

import read_s


def files(path):
    """Read a single profile or all parts including the terminal state."""
    seq = [path / "ir"]
    seq.extend(sorted(path.glob("ir.*"), key=lambda p: int(p.suffix[1:])))
    return seq


def self_events(path):
    """Charge the rows following calls= only to the call edge. Reconcile self costs separately."""
    table = defaultdict(Counter)
    full = Counter()
    for source in files(path):
        lines = source.read_text().splitlines()
        assert "positions: line" in lines
        assert "events: " + " ".join(read_s.EVENTS) in lines
        known = {}
        for s in lines:
            if m := re.match(r"c?(fn|fi|fe|fl)=\((\d+)\) (.+)$", s):
                kind, ident, name = m.groups()
                key = (kind == "fn", ident)
                assert known.setdefault(key, name) == name
        calling = False
        fn = origin = None
        line = None
        total = Counter()
        for s in lines:
            if m := re.match(r"(fn|fi|fe|fl)=\((\d+)\)", s):
                kind, num = m.groups()
                if kind == "fn":
                    fn = known[True, num]
                    line = None
                else:
                    origin = known[False, num]
            elif s.startswith("calls="):
                assert not calling
                calling = True
            elif s and s[0] in "0123456789*+-":
                location, *events = s.split()
                if location[0] in "+-*":
                    assert line is not None
                    if location != "*":
                        line += int(location)
                else:
                    line = int(location)
                assert line >= 0 and fn and origin
                if calling:
                    calling = False
                    continue
                cost = read_s.vector(events)
                total.update(cost)
                table[fn, origin, line].update(cost)
        assert not calling
        for field in ("summary:", "totals:"):
            (summary,) = [read_s.vector(s.split()[1:]) for s in lines if s.startswith(field)]
            assert total == summary, (source, total, summary)
        full.update(total)
    recorded = read_s.vector(
        re.search(r"Collected : ([0-9 ]+)", (path / "trace").read_text())[1].split()
    )
    assert full == recorded
    return full, table


def explain(label, first, last):
    """Report all differences using the profile's own source coordinates, with signed deltas."""
    (x, a), (y, b) = first, last
    count = Counter()
    changes = Counter()
    for k in sorted(a.keys() | b.keys()):
        d = a[k].copy()
        d.subtract(b[k])
        if not any(d.values()):
            continue
        count.update(d)
        for t in read_s.EVENTS:
            changes[t] += int(d[t] != 0)
        name, file, line = k
        file = file.split("/library/")[-1].split("/src/open/")[-1]
        print("different", label, *[d[t] for t in read_s.EVENTS], name, file, line)
    u = x.copy()
    u.subtract(y)
    assert u == count
    print(
        "locations",
        label,
        *[changes[k] for k in read_s.EVENTS],
        "total",
        *[count[k] for k in read_s.EVENTS],
    )
    return changes, count
