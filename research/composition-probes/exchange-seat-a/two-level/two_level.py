"""Two-level fair class: does the parent/child trade ever net positive? (2026-12-12-0135-seat-a-forced-level#1)

Class: an 8-site parent word p (p[0] = 1, so it starts at a cut; the rest unknown) under full
1110 grandparent offers, and above it a 16-site child word c in the fair class of 00:50 (both
ends unknown). That is 128 x 65,536 = 2^23 words. Exact minimax over it is too large, so this
bounds it from above with one explicit reader: Smart LTR on the parent (its calls c8 and the
pairs it pays), then Smart LTR on the child under those offers. That reader's worst total over
the whole class, max over p of c8(p) + max over c of child(p, c), is an upper bound on the
two-level minimax. If it is 18 = 3/4 x 24, no reader is forced into a net excess at two levels.

Also reports the per-parent split, the parents where the child level overshoots, and words the
tile rule cannot read (counted, not skipped silently).
"""
from collections import Counter
from itertools import product
from multiprocessing import Pool
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
P = run_path(str(PROBES / "exchange-seat-a/tile-window/parents.py"))
smart_paid = P["smart_paid"]
GP_BASE = {j for j in range(9) if int("1110"[(j // 2) % 4]) == j % 2} | {0}


def per_parent(p):
    c8, paid8 = smart_paid(p, GP_BASE)
    if paid8 is None:
        return p, None, None, None, None
    base16 = {j for j in range(17) if p[(j // 2) % 8] == j % 2 and (j // 2) % 8 in paid8} | {0}
    worst, failed = 0, 0
    for c in product((0, 1), repeat=16):
        k, _ = smart_paid(c, base16)
        if k is None:
            failed += 1
        else:
            worst = max(worst, k)
    return p, c8, sorted(paid8), worst, failed


if __name__ == "__main__":
    import os
    parents = [p for p in product((0, 1), repeat=8) if os.environ.get("FAIR") == "1" or p[0] == 1]
    with Pool() as pool:
        rows = pool.map(per_parent, parents)
    bad = [r for r in rows if r[1] is None]
    rows = [r for r in rows if r[1] is not None]
    totals = Counter(r[1] + r[3] for r in rows)
    split = Counter((r[1], r[3]) for r in rows)
    print(f"parents: {len(parents)}; parent words the tile rule cannot read: {len(bad)}; "
          f"child words it cannot read (all parents): {sum(r[4] for r in rows)}")
    print("Smart LTR two-level worst total c8 + child-worst over the class:", max(totals), " (3/4 x 24 = 18)")
    print("distribution of per-parent totals:", dict(sorted(totals.items())))
    print("(parent calls, child worst): count  ->", dict(sorted(split.items())))
    for r in sorted(rows, key=lambda r: -(r[1] + r[3]))[:5]:
        print(f"  parent {''.join(map(str, r[0]))}: parent {r[1]} calls (pays {r[2]}), child worst {r[3]}, total {r[1] + r[3]}")
