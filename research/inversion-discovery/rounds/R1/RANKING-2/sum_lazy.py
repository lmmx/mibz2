#!/usr/bin/env python3
"""Aggregate lazy_long.jsonl (13 blocks) and re-derive the orbit lazy-claim margins with the measured
skipped-long share instead of the assumed 10% of U (orbit-ruling-sets/price.py:45). Also two haircut checks."""
import json, os
HERE = os.path.dirname(os.path.abspath(__file__))
rows = [json.loads(l) for l in open(os.path.join(HERE, "lazy_long.jsonl"))]
M1, LONG = 26_567_581, 9.45                      # x1 m; pf long-spell price per walked long visit (price.py:6)
BAR, ALPHA = 8.052, 0.1641                       # holes bar pf; plan.py:51
HBAR = BAR / (1 - ALPHA)
m = sum(r["m"] for r in rows)
print("blocks", sorted(r["id"] for r in rows), "m", m)
agg = {}
for L in ("4", "8", "16"):
    U = sum(r["lazy"][L]["U"] for r in rows); lg = sum(r["lazy"][L]["long"] for r in rows)
    lt = sum(r["lazy"][L]["lit"] for r in rows)
    agg[L] = (U / m, lg / U)
    print(f"lazy L={L}: U/m {U/m:.4f} long share {lg/U:.4f} literal share {lt/U:.4f}")
U = sum(r["strands_all"]["U"] for r in rows); lg = sum(r["strands_all"]["long"] for r in rows)
print(f"all strand right members: U/m {U/m:.4f} long share {lg/U:.4f}  (candidate: twin 0.4628, mix 9.3%)")
# corrected margins; margins over 8.05 at c_t = 0 from orbit-ruling-sets.md:142-145
for L, lab, mg in (("8", "favourable", 7.70), ("8", "honest hot", 5.41), ("8", "honest DRAM", 2.54), ("16", "honest", 0.32)):
    Uf, sh = agg[L]
    d = (sh - 0.10) * Uf * M1 * LONG / 1e6
    walked = (1 - Uf) * M1
    mc = mg + d
    print(f"L={L:>2} {lab:12s}: margin {mg:+5.2f} -> {mc:+5.2f} (long-share corr {d:+5.2f}); net at c_t=0 {BAR+mc:5.2f};"
          f" c_t <= {max(mc,0)*1e6/walked:5.3f} ns (bar), {max(mc-(HBAR-BAR),0)*1e6/walked:5.3f} ns (haircut bar {HBAR:.2f})")
# periodicity Q2 loosest bound: every thin copyable row (5.00% m) at 6.807 ns/visit (periodicity check)
q2 = 0.05 * M1 * 6.807 / 1e6
print(f"periodicity Q2 loosest bound {q2:.2f} ms vs bar {BAR:.2f} / haircut bar {HBAR:.2f}")
# phrase-end-ranks forced selects; visit-lower-bound tour floor
print(f"phrase-end forced selects 13.07M x 1.33 = {13.07*1.33:.2f} ms (ceiling 11.07 -> <= {11.07/1.33:.2f}M = {11.07/1.33/15.141602:.3f} r)")
print(f"visit-lower-bound 121.6M x (0.9326+0.2151) = {121.6*(0.9326+0.2151):.1f} ms; chase floor alone {121.6*0.9326:.1f}")
