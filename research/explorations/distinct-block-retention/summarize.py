#!/usr/bin/env python3
"""Like-for-like summary of results/blocks.tsv: groups x routes, Open against Open."""
import csv
import statistics as st
import sys
from collections import defaultdict

rows = list(csv.DictReader(open(sys.argv[1] if len(sys.argv) > 1 else "results/blocks.tsv"), delimiter="\t"))
for r in rows:
    for k, v in r.items():
        if k not in ("sample", "file", "route"):
            r[k] = int(v)
    j = int(r["file"][1:3]) if r["sample"] != "prefix1214" else -1
    r["group"] = {
        "bench1019": "A bench1019 odd j",
        "win1214": "B win1214 odd j" if j % 2 == 1 else "C win1214 even j",
        "prefix1214": "D prefix1214",
    }[r["sample"]]
    r["is_open"] = r["route"].startswith("open")
    r["full"] = r["n"] >= 800_000


def S(rs, k):
    return sum(r[k] for r in rs)


def line(name, rs):
    if not rs:
        return f"{name:28s} (none)"
    n = S(rs, "n")
    m = S(rs, "m")
    mn = [r["m"] / r["n"] for r in rs if r["n"]]
    q = st.quantiles(mn, n=4) if len(mn) > 3 else [0, 0, 0]
    return (f"{name:28s} blk {len(rs):5d} n {n/1e6:8.1f}M  m/n {m/n:.4f} [q {q[0]:.3f} {q[1]:.3f} {q[2]:.3f}]  "
            f"rec/n {S(rs,'records')/n:.4f}  huff/n {S(rs,'huff_syms')/n:.4f}  strips/n {S(rs,'strips')/n*1e3:.2f}e-3  "
            f"steps/n {S(rs,'steps')/n*1e3:.2f}e-3  bands/n {S(rs,'bands')/n*1e3:.2f}e-3  "
            f"lit {S(rs,'w1')/m:.3f} inl {(m-S(rs,'w1')-S(rs,'w17'))/m:.3f} long {S(rs,'w17')/m:.4f}  "
            f"word {n/m:.2f}B  nonascii {S(rs,'nonascii')/n:.4f}  digits {S(rs,'digits')/n:.4f}")


groups = sorted({r["group"] for r in rows})
print("== route share by group (blocks / share of rows n) ==")
for g in groups:
    rs = [r for r in rows if r["group"] == g]
    n = S(rs, "n") or 1
    by = defaultdict(list)
    for r in rs:
        by[r["route"]].append(r)
    print(f"{g:22s} " + "  ".join(f"{k} {len(v)} ({S(v,'n')/n:.1%})" for k, v in sorted(by.items())))
print("\n== Open blocks (production route), full-size n >= 800k ==")
for g in groups:
    print(line(g, [r for r in rows if r["group"] == g and r["is_open"] and r["full"]]))
print("\n== every run-route block, n >= 800k, Open forced (same denominator, admission ignored) ==")
for g in groups:
    print(line(g, [r for r in rows if r["group"] == g and r["takes_runs"] and r["full"]]))
print("\n== Open blocks, any n ==")
for g in groups:
    print(line(g, [r for r in rows if r["group"] == g and r["is_open"]]))
print("\n== per window (run-route, forced, n >= 800k): m/n, nonascii ==")
by = defaultdict(list)
for r in rows:
    if r["takes_runs"] and r["full"] and r["sample"] != "prefix1214":
        by[(r["sample"], r["file"][:3])].append(r)
for (s, f), rs in sorted(by.items(), key=lambda x: (x[0][1], x[0][0])):
    print(f"  {s:10s} {f}  blk {len(rs):3d}  m/n {S(rs,'m')/S(rs,'n'):.4f}  open {sum(r['is_open'] for r in rs):3d}  nonascii {S(rs,'nonascii')/S(rs,'n'):.4f}  digits {S(rs,'digits')/S(rs,'n'):.3f}")
pre = [r for r in rows if r["sample"] == "prefix1214" and r["takes_runs"] and r["full"]]
print("\n== prefix in 8 consecutive slices (run-route forced, n >= 800k) ==")
k = len(pre) // 8
for i in range(8):
    rs = pre[i * k:(i + 1) * k]
    print(f"  slice {i}: blk {len(rs)}  m/n {S(rs,'m')/S(rs,'n'):.4f}  open {sum(r['is_open'] for r in rs)}  nonascii {S(rs,'nonascii')/S(rs,'n'):.4f}")
