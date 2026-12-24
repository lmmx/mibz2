"""R5 two-coordinate-induction, B3-LP3: HYBRID tours. Open's own visits stay available at Open's realised price
and only the pieces that replace them are built by itinerary following.

Same space-tracked constraints as lpbound2.py. Columns (sig, 1, 2) = an ordinary Open visit (one link, wired)
priced at Open's realised marginal visit wire 0.338 + chase 1.433 + spell 1.729 = 3.500 ns (prices s3 stage
table, pf), so the all-Open solution reproduces ThinQ+Bands->Output 107.65 ms exactly. Every other piece (w, l)
costs TILE l + PIECE + Vn w, Vn = chase 1.433 + spell 1.729 per S-visit (its links come from the construction;
long-word extras uncharged). body = 26.5676 x cost/m + settle 14.50 + rle1/crc 0.16.
usage: python3 lpbound3.py
"""
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
from lpbound import simplex, MX1, BUDGET, D  # noqa: E402
import lpbound2 as L2  # noqa: E402

OPEN_VISIT = 0.338 + 1.433 + 1.729
FIXED = 14.50 + 0.16


def solve(TILE, PIECE, Vn, s_fix=None):
    sig, w, l, A, rhs, kind = L2.build(s_fix)
    cost = TILE * l + PIECE + Vn * w
    is_open = (w == 1) & (l == 2)
    cost = np.where(is_open, OPEN_VISIT, cost)
    sc = w * l
    res = simplex(cost / sc, A / sc, rhs, kind)
    if res is None:
        return None
    xs, val, its = res
    x = xs / sc
    cov = x * w * l / 2.0
    body = val * MX1 / 1e6 + FIXED
    return dict(body=round(body, 2), open_share=round(float(cov[is_open].sum()), 4), S=round(float((x * w).sum()), 4),
                P=round(float(x.sum()), 4), its=its,
                mix=[(str(sig[j]), int(w[j]), int(l[j]), round(float(cov[j]), 4)) for j in np.argsort(-cov)[:10] if cov[j] > 1e-4])


if __name__ == "__main__":
    lines = []
    pr = lambda s: (lines.append(s), print(s, flush=True))
    pr(f"hybrid LP (Open visits at {OPEN_VISIT:.3f} ns + itinerary-built pieces); all-Open = "
       f"{OPEN_VISIT * MX1 / 1e6 + FIXED:.2f} ms (ThinQ+Bands->Output replaced 107.65); budget {BUDGET}")
    for TILE, PIECE, Vn, tag in [(2.84, 15.0, 3.162, "REALISED: TILE 2.84 (P9.3), PIECE 15 (P10.2), Vn = Open chase+spell 3.162"),
                                 (2.84, 5.92, 3.162, "TILE 2.84, PIECE seal floor 5.92, Vn 3.162"),
                                 (2.84, 5.92, 1.19, "TILE 2.84, PIECE 5.92, Vn = L1 MLP 0.67 + word_copy_le16 0.52"),
                                 (1.33, 5.92, 3.162, "ALLOWANCE: TILE 1.33 = one L2 MLP hop (P9.3 rejects), PIECE 5.92, Vn 3.162"),
                                 (1.33, 5.0, 1.19, "ALLOWANCE: TILE 1.33, PIECE 5 (P10.2 record-only), Vn 1.19")]:
        o = solve(TILE, PIECE, Vn)
        pr(f"\n{tag}\n  LP min body = {o['body']:.2f} ms x1 (budget {BUDGET}; margin {BUDGET - o['body']:+.2f}; saving vs Open "
           f"{107.65 - o['body']:.2f}); Open-visit share {o['open_share']}, |S| {o['S']} m, pieces {o['P']} m [{o['its']} pivots]")
        pr("  optimal mix (start space, w, l, share of points): " + str(o["mix"]))
    open(D + "lpbound3.txt", "w").write("\n".join(lines) + "\n")


def breakeven(PIECE, Vn, target=BUDGET):
    """smallest TILE (ns per itinerary step of a piece) at which the hybrid LP no longer beats the budget"""
    lo, hi = 0.5, 40.0
    for _ in range(30):
        mid = (lo + hi) / 2
        if solve(mid, PIECE, Vn)["body"] < target:
            lo = mid
        else:
            hi = mid
    return hi


if __name__ == "__main__":
    for PIECE, Vn in [(15.0, 3.162), (20.0, 3.162), (5.92, 3.162), (5.92, 1.19)]:
        t = breakeven(PIECE, Vn)
        s = f"break-even TILE (hybrid LP body = {BUDGET}) at PIECE {PIECE}, Vn {Vn}: {t:.2f} ns per piece-step"
        lines.append(s)
        print(s, flush=True)
    open(D + "lpbound3.txt", "w").write("\n".join(lines) + "\n")
