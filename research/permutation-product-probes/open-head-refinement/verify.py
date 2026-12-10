#!/usr/bin/env python3
"""Reproduce the small selected-subset and malformed-input guards."""
import itertools
import json
from pathlib import Path

from check import analyse, bwt, geometry, primitive

root = Path(__file__).resolve().parent
count = 0
for n in range(1, 8):
    for word in itertools.product('01', repeat=n):
        if not primitive(word):
            continue
        runs, primary, _ = bwt(list(word))
        heads = geometry(runs, primary)[3] - {0}
        for subset in [set(), heads, {min(heads)} if heads else set()]:
            for limit in (0, 1, 16):
                analyse(runs, primary, subset, limit)
                count += 1
bad = 0
for args in [([], 0), ([['a', 0]], 0), ([['a', 1], ['a', 1]], 0),
             ([['a', 2]], 0), ([['a', 1]], 1)]:
    try:
        analyse(*args)
    except ValueError:
        bad += 1
    else:
        raise AssertionError(args)
summary = dict(subset_checks=count, malformed_or_nonprimitive_rejections=bad,
               seam_101=analyse(*bwt(list('101'))[:2], limit=1)['tuples'])
assert summary == json.loads((root / 'subset-results.json').read_text())
print(json.dumps(summary, indent=2, sort_keys=True))
