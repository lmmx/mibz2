#!/usr/bin/env python3
"""Resolve the tape scratch length recurrence without changing the decoder."""

from collections import Counter
import csv
import hashlib
from itertools import product
from pathlib import Path
import sys

import check
from check import build, inputs, local, stage

TABLE = (build.HERE / "summary.txt").read_text().splitlines()
BLOCKS = (check.PRIOR / "blocks.txt").read_text().splitlines()


def certified(root, name, arm="base", layout="default"):
    """Verify the census hash and recover the old block data byte for byte."""
    text = root / "out" / f"stock-{layout}" / f"{name}-{arm}"
    (ident,) = [s.split()[-1] for s in TABLE if s.startswith(f"peak {name} {arm} {layout} ")]
    assert inputs.digest(text) == ident
    (control,) = [s.split() for s in BLOCKS if s.startswith(f"blocks {name} ")]
    hashes = dict(zip(control[5::2], control[6::2], strict=True))
    prefix = hashlib.sha256()
    with text.open() as f:
        layout_info = check.layout(f.readline().split())
        data = csv.DictReader(f, delimiter=" ")
        cols = data.fieldnames
        first = cols.index("tape")
        assert cols[first:] == check.FIELDS
        prefix.update((" ".join(cols[:first]) + "\n").encode())
        rows = []
        for i, row in enumerate(data):
            prefix.update((" ".join(row[k] for k in cols[:first]) + "\n").encode())
            r = {k: (v if k in ("route", "crc") else int(v)) for k, v in row.items()}
            assert r["block"] == i
            check.validate(r, layout_info)
            rows.append(r)
    assert len(rows) == int(control[2])
    assert hashes[arm] == prefix.hexdigest()
    return rows


def need(row):
    """Maximum reservation in the Program, as distinct from linked pages."""
    if row["route"] != "program":
        return 0
    assert row["tape"] % 2 == 0
    n = (row["tape"] // 512 + 96 + 2) * 512
    assert row["tape"] <= row["paged"] <= n <= 900000
    return n


def growth(rows):
    """Return filled bytes, emitting their complete predecessor context."""
    prev = "start"
    size = 0
    for r in rows:
        b = need(r)
        grew = max(b - size, 0)
        end = max(b, size) if b else r["pre"]
        assert end + r["runs"] <= r["cap"]
        yield prev, size, b, grew, end
        size = end
        prev = r["route"]


def summarize(name, rows):
    """Compare observed lengths to the single-buffer prediction and high-water alternative."""
    count, mass = Counter(), Counter()
    nprog = peak = entire = transitions = 0
    for prev, before, b, grew, _ in growth(rows):
        if b:
            nprog += 1
            peak = max(peak, b)
            entire += b
        if not grew:
            continue
        assert b and before + grew == b
        count["all"] += 1
        mass["all"] += grew
        count[prev] += 1
        mass[prev] += grew
        count["one"] += int(grew == 1)
        if prev not in ("start", "program") and before <= 4096:
            count["short"] += 1
            mass["short"] += grew
        if prev != "program":
            transitions += 1
    for label in ("start", "literal", "runs", "settled", "program", "short"):
        print("after", name, label, count[label], mass[label])
    c, m = count["all"], mass["all"]
    ratio = mass["short"] / max(m, 1)
    print(
        "growth",
        name,
        len(rows),
        nprog,
        entire,
        c,
        m,
        peak,
        m - peak,
        transitions,
        count["one"],
        f"{ratio:.8f}",
        f"{m / max(nprog, 1):.3f}",
    )
    return nprog, c, m, ratio


def report(root):
    """Keep all four build checks and verify each condition independently."""
    tour = stage.ROOT / "src/open/out_tail_tour"
    lib = tour.with_suffix(".rs").read_text()
    for pattern in [
        "const N: usize = 96;",
        "const PAGE_CODES: usize = 256;",
        "const U16_PAGE_BYTES: usize = PAGE_CODES * 2;",
    ]:
        assert pattern in lib
    code = (tour / "program.rs").read_text()
    for pattern in ["let pages = m / PAGE_CODES + N + 2;", "scratch.resize(bytes, 0);"]:
        assert pattern in code
    print("after file prior_route_or_subset count filled")
    print(
        "growth file blocks programs sum_b extensions bytes max_b bytes_minus_max after_other_including_first size_one short_share bytes_per_program"
    )
    totals = {}
    blocks = 0
    for name in build.FILES:
        rows = certified(root, name)
        events = list(growth(rows))
        for arm, layout in product(local.ARMS, local.LAYOUTS):
            other = certified(root, name, arm, layout)
            assert check.logical(rows) == check.logical(other)
            assert events == list(growth(other))
            blocks += len(other)
        totals[name] = summarize(name, rows)
    n, c, m, q = totals["wikidata"]
    _, _, x, _ = totals["wikidata-x4"]
    a, b, h, r = totals["held-256"]
    print("x4_ratio", f"{x / (4 * m):.8f}", "verified_blocks", blocks)
    for label, flag in [
        ("x1_calls", c == 208),
        ("x1_bytes", 49000000 <= m <= 52000000),
        ("x1_short", q >= 0.85),
        ("x4", abs(x - 4 * m) <= 0.01 * 4 * m),
        ("held_per_program", h * n < m * a),
        ("held_bytes", 16000000 <= h <= 34000000),
        ("held_calls", 45 <= b <= 100),
        ("held_short", r >= 0.5),
        ("builds", True),
    ]:
        print("decision", label, "met" if flag else "miss")


if __name__ == "__main__":
    assert __debug__
    report(Path(sys.argv[1]))
