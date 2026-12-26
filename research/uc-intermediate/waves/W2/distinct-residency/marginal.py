"""Marginal residency cost of one more retained row (for W1 short-context Body A's distinct sign).

Per block b and stream s (replay at GEOM, imm order): E_b,s = priced cost_b,s - rate_x1,s * events_b,s, the cost the
count model does not charge (price.py classes and prices; rate_x1 = the x1 spread sample's priced cost per event).
The x1-dense control shows the excess is a function of m (links size), not of the corpus. Fit E_b (chase + wiring
rows, the streams whose events are retained rows) against m over all 36 blocks (x1 spread, x1 dense, distinct DEV):
  linear  E = c0 + c1 m             -> marginal c1
  capacity form per row: miss(m) = a - b / m  =>  m * miss(m) = a m - b  => marginal misses per added row = a
Output: marginal ns per added retained row at central, lo and hi prices, and Body A's distinct net
  net = 5.49 - 812,142 * 3.8835 * p * 1e-6   (W1 short-context-blocks.md Body A, frozen: +5.49 x1-eq ms at p = 0)
Usage: python3 marginal.py [GEOM]
"""
import sys
import numpy as np
from price import load, cost, PRICE, CLS

GEOM = sys.argv[1] if len(sys.argv) > 1 else "L3_2M"
ROWS = ("chase", "wire_e", "page_r", "slots", "widths", "page_w", "q_read")
if __name__ == "__main__":
    data = {t: load(t, "imm", GEOM) for t in ("x1", "x1dense", "distinct")}
    evx, perx = data["x1"]
    for end, name in ((0, "central"), (1, "lo"), (2, "hi")):
        rate = {}
        for s in ROWS:
            c, e = cost(perx, evx, sorted(evx), s, end)
            if s == "chase":   # the turn issue is charged per turn; keep only the miss part in the excess
                c -= 0.255 * sum(evx[q]["turns"] for q in evx)
            rate[s] = c / e
        ms, es, tags = [], [], []
        for t, (ev, per) in data.items():
            for q in sorted(ev):
                tot = 0.0
                for s in ROWS:
                    c, e = cost(per, ev, [q], s, end)
                    if s == "chase":
                        c -= 0.255 * ev[q]["turns"]
                    tot += c - rate[s] * e
                ms.append(ev[q]["m"]); es.append(tot); tags.append(t)
        ms, es = np.array(ms, float), np.array(es)
        c1, c0 = np.polyfit(ms, es, 1)
        hi_m = ms > 150_000
        d1, d0 = np.polyfit(ms[hi_m], es[hi_m], 1)
        # capacity form on the chase misses alone, at this end's L3-hit turn price
        dl3 = PRICE["chase"][end][1]
        L2 = []
        for t, (ev, per) in data.items():
            for q in sorted(ev):
                L2.append((ev[q]["m"], per[(q, "chase")][1] + per[(q, "chase")][2]))
        L2 = np.array(L2, float)
        A = np.vstack([L2[:, 0], -np.ones(len(L2))]).T
        (a, b), *_ = np.linalg.lstsq(A, L2[:, 1], rcond=None)
        xr = rate["chase"] / dl3     # x1 average chase misses per row
        p_cap = (a - xr) * dl3
        wire = rate["wire_e"]
        print(f"[{name}] linear fit all 36: E = {c0:,.0f} + {c1:.3f} m ns/blk; m > 150K only (24 blks): slope {d1:.3f}"
              f" ns/row; capacity fit chase misses/blk = {a:.3f} m - {b:,.0f}: marginal miss {a:.3f} vs x1 average"
              f" {xr:.3f} -> chase marginal excess {p_cap:.3f} ns/row")
        for p in sorted({round(c1, 3), round(d1, 3)}):
            print(f"    Body A distinct net at p = {p:.3f}: {5.49 - 812_142 * 3.8835 * p * 1e-6:+.2f} x1-eq ms")
    print(f"Body A flip point: p* = {5.49 / (812_142 * 3.8835 * 1e-6):.3f} ns per added row")
