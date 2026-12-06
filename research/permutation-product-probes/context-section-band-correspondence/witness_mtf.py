#!/usr/bin/env python3
"""Locality witness: two single-cycle BWT columns whose MTF symbol streams agree
on every position up to and including the whole context interval I(w) and its
image rows, yet whose derived columns L_D differ. MTF is a left-to-right
row-order recoding, so no prefix of it fixes L_D."""
import itertools, json, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from check import forward, context_interval, induced, cycles_of  # noqa: E402

def mtf(col):
    table, out = sorted(set(b"abc")), []
    for ch in col:
        i = table.index(ch); out.append(i); table.insert(0, table.pop(i))
    return out

def ld(col, w):
    fl, labels = forward(col)
    rows = context_interval(fl, labels, w)
    ret = induced(fl, labels, rows)
    arr = {t: wd for (t, wd) in ret.values()}
    return rows, [arr[x].decode() for x in rows]

best = None
n, w = 12, b"a"
for t in itertools.product(b"abc", repeat=n):
    c1 = bytes(t)
    if cycles_of(forward(c1)[0])[1] != 1:
        continue
    rows, d1 = ld(c1, w)
    if len(rows) < 3:
        continue
    # vary only the last 3 rows (outside I(a), which is a prefix of the rows)
    for tail in itertools.permutations(c1[-3:]):
        c2 = c1[:-3] + bytes(tail)
        if c2 == c1 or cycles_of(forward(c2)[0])[1] != 1:
            continue
        rows2, d2 = ld(c2, w)
        if rows2 == rows and d2 != d1 and rows[-1] < n - 3:
            m1, m2 = mtf(c1), mtf(c2)
            agree = next(i for i in range(n) if m1[i] != m2[i])
            best = {"w": "a", "L1": c1.decode(), "L2": c2.decode(), "I(w)": rows,
                    "mtf1": m1, "mtf2": m2, "mtf_agree_prefix": agree,
                    "L_D1": d1, "L_D2": d2}
            break
    if best:
        break
print(json.dumps(best))
