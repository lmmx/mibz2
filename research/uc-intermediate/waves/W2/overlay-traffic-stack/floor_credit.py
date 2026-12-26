"""Frozen-rule B/B at the interval-graph floor (floor.py): an upper bound on what any worker-lived-only overlay stack
can be credited under MODEL s4.  Every overlay-removable structure (flat, strips, lit/one, and syms in the hazard
regime) is credited at f(b) = min(1, (WS_open(b) - floor(b)) / excess(b)), apportioned by size, plus A2's measured
68.6 MB.  The LUT is outside the frozen WS (MODEL s4 list) and is not counted.
Usage: python3 -B floor_credit.py > out/floor-credit.txt"""
import model as M
from ledger import sizes, ws, OUT_KIB, L3, LEDGER_FN, A2_MB, cliff_shares
from floor import floor

sh, both = cliff_shares()
cl = {"flat": LEDGER_FN["flat"], "litone": LEDGER_FN["bitmaps"], "strips": LEDGER_FN["front"] * sh["strips"],
      "syms": LEDGER_FN["memcpy"] * sh["syms"]}
P = M.rd(M.PARAMS["x1"])
print("regime\tfloor WS mean (alloc)\tfit\tcredited MB x4 (+A2)\tB/B\tbest stack B/B (ledger.txt)")
for strict, keys, best in ((False, ["flat", "strips", "litone", "syms"], "3.416"), (True, ["flat", "strips", "litone"], "3.609")):
    num = {k: 0.0 for k in keys}; den = {k: 0.0 for k in keys}; fl = []; fit = 0
    for p in P:
        d = sizes(p)
        f0, _ = floor(p, d, strict, "q_alloc")
        a0 = ws(p, [])[0]
        exc = a0 + OUT_KIB - L3
        f = 1.0 if exc <= 0 else min(1.0, (a0 - f0) / exc)
        fit += f0 + OUT_KIB < L3; fl.append(f0)
        for k in keys:
            num[k] += d[k] * f; den[k] += d[k]
    mb = sum(cl[k] * num[k] / den[k] for k in keys) + A2_MB
    print(f"{'strict' if strict else 'hazard'}\t{sum(fl)/len(fl):.1f}\t{fit}/{len(P)}\t{mb:.1f}\t{4.121 - 2 * mb / 838.8:.3f}\t{best}")
full = sum(cl.values()) + A2_MB
print(f"# ceiling with f = 1 on every block (all four structures, hazard): {full:.1f} MB -> {4.121 - 2 * full / 838.8:.3f} B/B")
