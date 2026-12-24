"""aggregate pieces.py output: pooled piece counts / pooled m, per coordinate pair and power k"""
import json
import sys

rows = [json.loads(l) for l in open(sys.argv[1])]
M = sum(r["m"] for r in rows)
print(f"blocks {[r['id'] for r in rows]}  m = {M:,}  n = {sum(r['n'] for r in rows):,}  r = {sum(r['r'] for r in rows):,}"
      f"  thin runs = {sum(r['thin_runs'] for r in rows):,}")
for key in ("p_G", "p_Ginv", "p_Q", "p_Qinv", "cells_D", "cells_I", "P_QG", "P_GQ", "P_Phi"):
    v = sum(r[key] for r in rows)
    print(f"  {key:8s} {v:9,d}  {v / M:.4f} m")
print("  factor bound P(QG) <= p_G + p_Q - 1 on all blocks:", all(r["check_factor_bound"] for r in rows))
print("  repairs (cells_D - P_GQ):", sum(r["cells_D"] - r["P_GQ"] for r in rows),
      " (cells_I - P_QG):", sum(r["cells_I"] - r["P_QG"] for r in rows))
cs = ["D", "I", "I2", "I3", "I4", "I8"]
P = {}
for r in rows:
    for k, v in r["pieces"].items():
        a = P.setdefault(k, [0, 0])
        a[0] += v["lab"]
        a[1] += v["tr"]
summary = []
for k in [0, 1, 2, 3, 4, 8]:
    print(f"\nPsi^{k}: labelled pieces / m (rows = domain coordinate, columns = image coordinate; I = I_1, D = I_0)")
    print("        " + "".join(f"{c:>8s}" for c in cs))
    best, bests = None, None
    for d in cs:
        line = f"{d:>8s}"
        for c in cs:
            key = f"{d}->{c} k={k}"
            if key in P:
                x = P[key][0] / M
                line += f"{x:8.4f}"
                if best is None or x < best[0]:
                    best = (x, key)
                if d == c and (bests is None or x < bests[0]):
                    bests = (x, key)
            else:
                line += f"{'-':>8s}"
        print(line)
    print(f"  cheapest pair: {best[1]} {best[0]:.4f} m" + (f";  cheapest self-coordinate: {bests[1]} {bests[0]:.4f} m" if bests else ""))
    summary.append((k, best, bests))
print("\nsummary (k, cheapest any pair, cheapest self pair):")
for k, b1, b2 in summary:
    print(f"  k={k}: {b1[1]:14s} {b1[0]:.4f} m   self: {(b2[1] if b2 else '-'):14s} {(b2[0] if b2 else float('nan')):.4f} m")
