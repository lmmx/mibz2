#!/usr/bin/env python3
"""Validate the second reading of the same observations under MASK-RULE."""

from collections import Counter, defaultdict
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
import re
import sys
from unittest.mock import patch

import account
from account import EVENTS, FIXED, old
from collect import P, ROLES, SIZES, folder
from mask_counts import counts

FIELDS = (old.BOUNDARY, old.WIRE, old.SPARSE, old.PLAIN, old.OLD)
PAIRS = (("Ir", "Dw"), ("I1mr", "D1mw"), ("ILmr", "DLmw"), ("ILdmr", "DLdmw"))


def row(fields):
    """Decode a cost line, including Callgrind's suppressed trailing zeroes."""
    assert 1 <= len(fields) <= len(EVENTS)
    v = Counter(dict(zip(EVENTS, map(int, fields))))
    assert min(v.values()) >= 0
    return v


def graph(lines, fields=FIELDS, arcs=None):
    """Sum self lines and account for incoming and outgoing calls independently."""
    names = {}
    for line in lines:
        if m := re.match(r"c?fn=\((\d+)\) (.+)$", line):
            assert names.setdefault(m[1], m[2]) == m[2]
    mapping = {k: [i for i, v in names.items() if v.endswith(k)] for k in fields}
    assert all(len(ids) <= 1 for ids in mapping.values())
    labels = {i: k for k, ids in mapping.items() for i in ids}
    assert len(labels) == sum(map(len, mapping.values()))
    direct, incoming, outgoing = (defaultdict(Counter) for _ in range(3))
    calls, collected = Counter(), Counter()
    src = dst = None
    number = 0
    for line in lines:
        if m := re.match(r"(c?)fn=\((\d+)\)", line):
            assert dst is None and number == 0 and m[2] in names
            if m[1]:
                dst = labels.get(m[2], m[2])
            else:
                src = labels.get(m[2], m[2])
        elif line.startswith("calls="):
            assert dst is not None and number == 0
            number = int(line.split()[0].split("=")[1])
            assert number > 0
        elif re.match(r"^(?:\*|[+-]?\d+) ", line):
            assert src is not None
            values = row(line.split()[1:])
            if dst is None:
                direct[src].update(values)
                collected.update(values)
            else:
                assert number > 0
                incoming[dst].update(values)
                outgoing[src].update(values)
                calls[dst] += number
                if arcs is not None and dst in fields:
                    arcs[src, dst].update(values)
                    arcs[src, dst]["calls"] += number
                dst, number = None, 0
        else:
            assert not line.startswith(("jump=", "jcnd=", "0x"))
    assert dst is None and number == 0
    residual = {k: [direct[k][e] + outgoing[k][e] - incoming[k][e] for e in EVENTS] for k in fields}
    return calls, incoming, collected, residual


def certificate(
    dest, capacity, item, layout, arm, *, fields=FIELDS, boundary=old.BOUNDARY, arcs=None
):
    """Check retained file identities even when the original binaries are not installed."""
    cert = P / "results-S"
    profiles = (cert / f"assembly-profile-{layout}.txt").read_text().splitlines()
    i = profiles.index(f"{arm} profile")
    exe = profiles[i + 1].split()[2]
    assert profiles[i + 2].startswith("aa ") and "vpmaskmovd 0 " in profiles[i + 2]
    assert profiles[i + 3].startswith("avx ") and "vpmaskmovd 3 " in profiles[i + 3]
    truth = next(
        x.split()
        for x in (cert / "manifest.txt").read_text().splitlines()
        if x.startswith(item + " ")
    )
    size, expected = truth[2], truth[4]
    assert (dest / "checked").read_text().split() == [dest.name, exe, size, expected, "0"]
    lines = (dest / "ir").read_text().splitlines()
    trace = (dest / "trace").read_text()
    driver, data, n = next(s for s in lines if s.startswith("cmd:")).split()[1:]
    assert driver.endswith(f"/build/prof-{arm}/target-{layout}/release/examples/handoff")
    assert data.endswith(f"/{item}.bz2") and n == size
    assert f"Command: {driver} {data} {size}\n" in trace
    for line in [
        "creator: callgrind-3.24.0",
        f"cmd:  {driver} {data} {size}",
        "desc: I1 cache: 32768 B, 64 B, 8-way associative",
        "desc: D1 cache: 32768 B, 64 B, 8-way associative",
        f"desc: LL cache: {capacity * 1024} B, 64 B, {SIZES[capacity]}-way associative",
        "desc: Trigger: Program termination",
        "positions: line",
        "events: " + " ".join(EVENTS),
    ]:
        assert lines.count(line) == 1, line
    (logged,) = re.findall(r"Collected : ([0-9 ]+)", trace)
    (summary,) = [row(s.split()[1:]) for s in lines if s.startswith("summary:")]
    (total,) = [row(s.split()[1:]) for s in lines if s.startswith("totals:")]
    assert row(logged.split()) == total
    calls, incoming, collected, residual = graph(lines, fields, arcs)
    assert collected == total
    assert incoming[boundary] == summary
    return summary, total, calls, incoming, residual


def attribution(dest, delta, residue, active, count):
    """Require the same writer-only explanation at whichever scope is collected."""
    for e, diff in residue.items():
        if e == active:
            assert diff == [delta[k] for k in EVENTS], (dest.name, e, diff, delta)
        else:
            assert not any(diff), (dest.name, e, diff)
    for i, w in PAIRS:
        assert delta[i] == -delta[w]
    assert all(v == 0 for k, v in delta.items() if k not in {e for pair in PAIRS for e in pair})
    assert delta["Ir"] == count
    assert 0 <= delta["ILdmr"] <= delta["ILmr"] <= delta["I1mr"] <= delta["Ir"]


def conditional(root, cell, enabled):
    """Only use global fields with an independently explained difference at one writer."""
    capacity, item, layout, arm = cell
    dest = folder(root, *cell)
    n, keys, want = account.certificate(layout, item, arm)
    full, total, calls, inc, residue = certificate(dest, *cell)
    branch = {e: full[e] - v for e, v in zip(FIXED, want, strict=True)}
    delta = {e: total[e] - full[e] for e in EVENTS}
    print("drift", dest.name, *(branch[k] for k in FIXED))
    print("attribution", dest.name, *(delta[k] for k in EVENTS))
    assert all(branch[e] == 0 for e in ("Ir", "Bc", "Bi"))
    assert max(abs(branch[e]) for e in ("Bcm", "Bim")) <= 10

    active, inactive = (old.OLD, old.PLAIN) if arm == "base" else (old.PLAIN, old.OLD)
    assert calls[old.BOUNDARY] == calls[old.WIRE] == n
    assert calls[active] >= n and not any(inc[inactive].values())
    assert calls[old.SPARSE] == (n if arm == "s" else 0)
    part = inc[old.SPARSE]
    assert (part["Ir"] > 0) == (arm == "s")
    assert 0 < inc[active]["Ir"] <= inc[old.WIRE]["Ir"]
    assert all(0 <= inc[active][e] <= inc[old.WIRE][e] for e in EVENTS)
    assert all(0 <= inc[old.WIRE][e] + part[e] <= full[e] for e in EVENTS)
    attribution(dest, delta, residue, active, enabled[item] if arm == "s" else 0)
    print("edges", dest.name, calls[active], calls[inactive], calls[old.SPARSE])
    for label, values in (("all", full), ("writer", inc[old.WIRE]), ("recovery", part)):
        print("events", dest.name, label, *[values[k] for k in EVENTS])
        for suffix in ("r", "w"):
            assert (
                0
                <= values["DLdm" + suffix]
                <= values["DLm" + suffix]
                <= values["D1m" + suffix]
                <= values["D" + suffix]
            )
    exact = not any(delta.values()) and not any(branch.values())
    return exact, (keys, full, part)


def strict(root, cell):
    """Keep the original fail-fast verdict. Never change the strict reader."""
    with redirect_stdout(StringIO()):
        try:
            account.record(root, *cell)
        except AssertionError:
            return False
    return True


def report(root, live):
    """Gate the conditional arithmetic on the full observation set."""
    enabled = counts(root / "out")
    strict_results = {cell: strict(root, cell) for cell in ROLES} if live else {}
    valid = {}
    print("drift job", *FIXED)
    print("attribution job", *EVENTS)
    print("events job part", *EVENTS)
    print("edges job writer inactive sparse")
    for cell in ROLES:
        exact, valid[cell] = conditional(root, cell, enabled)
        print("strict", folder(root, *cell).name, "pass" if exact else "fail")
        if live:
            assert strict_results[cell] == exact
    # Supply the independently checked records to the original arithmetic.
    with patch.object(account, "record", lambda root, *cell: valid[cell]):
        account.report(root)


if __name__ == "__main__":
    assert __debug__ and sys.argv[2:] in ([], ["--replay"])
    report(Path(sys.argv[1]).resolve(), "--replay" not in sys.argv)
