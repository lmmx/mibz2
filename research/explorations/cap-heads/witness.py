"""Construct a same-histogram, same-primary, route-opposite BWT pair."""
import itertools
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "cost-map"))
from lean_verify import bwt_encode  # noqa: E402

p = 5
seen = {}
for ws in sorted(set(itertools.permutations([7] + [1] * 6 + [37]))):
    for labels in itertools.product(range(3), repeat=len(ws)):
        if any(a == b for a, b in zip(labels, labels[1:])):
            continue
        column = [a for a, w in zip(labels, ws) for _ in range(w)]
        psi = sorted(range(50), key=column.__getitem__)
        k = p
        out = []
        for _ in column:
            k = psi[k]
            out.append(column[k])
            if k == p:
                break
        if len(out) != 50:
            continue
        assert bwt_encode(bytes(out)) == (column, p)
        start = sum(ws[:ws.index(37)])
        thick = start <= p < start + 37
        key = tuple(sorted(zip(ws, labels)))
        seen[key, thick] = (ws, labels)
        if (key, not thick) in seen:
            for mark in (False, True):
                print("p", p, "m", 13 + mark, "widths and labels", seen[key, mark])
            sys.exit()
raise AssertionError("no witness")
