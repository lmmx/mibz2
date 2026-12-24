#!/usr/bin/env python3
"""PREDICTIONS.md's rule over a results directory: python3 score.py results"""
import collections, pathlib, statistics as st, sys

def table(path):
    d = collections.defaultdict(dict)
    for l in path.read_text().splitlines()[1:]:
        arm, r, *x = l.split("\t")
        d[arm][r] = [float(v) for v in x]
    return d

def q(xs):
    return st.quantiles(xs, n=4, method="inclusive")

def verdict(a):
    return "faster" if a[1] <= .98 and a[2] < 1 else "slower" if a[1] >= 1.02 and a[0] > 1 else "level"

def show(a):
    return f"{a[1]:.3f} [{a[0]:.3f}, {a[2]:.3f}] {verdict(a)}"

root = pathlib.Path(sys.argv[1])
print("A. the kernel alone, constructor plus elimination, buffers free")
for p in sorted(root.glob("kernel-*.tsv")):
    d = table(p)
    base = {r: sum(x) for r, x in d["shipped"].items()}
    for arm, rows in d.items():
        if arm not in ("shipped", "general"):
            print(f"  {p.stem:22} {arm:18} {show(q([sum(rows[r]) / base[r] for r in rows]))}")
print("B. in the decoder")
stage, wall = collections.defaultdict(list), collections.defaultdict(list)
for p in sorted(root.glob("insitu-*.tsv")):
    d = table(p)
    base = d["shipped"]
    print(f"  {p.stem}: shipped stage {st.median(v[0] for v in base.values()) / 1e6:.1f} ms, wall {st.median(v[1] for v in base.values()) / 1e6:.1f} ms")
    for arm in ("budget", "own-tape", "own-arena", "own-tape-arena"):
        rows = d[arm]
        s, w = (q([rows[r][i] / base[r][i] for r in rows]) for i in (0, 1))
        stage[arm].append(verdict(s)), wall[arm].append(verdict(w))
        back = next(iter(rows.values()))[3]
        print(f"    {arm:15} stage {show(s):34} wall {show(w):34} redone {back:.0f}")
print("Advances (stage faster in all of B, wall never slower):")
for arm, s in stage.items():
    print(f"  {arm:15}", "yes" if set(s) == {"faster"} and "slower" not in wall[arm] and len(s) == 8 else "no", dict(collections.Counter(s)))
