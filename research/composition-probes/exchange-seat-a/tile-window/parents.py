"""A 16-site analogue of the top-level overshoot (2026-12-12-0050-seat-a-tile-minimax#1).

The 32-site fair class is beyond exact search here (window.py: even 8-site windows of
Seat B's word did not finish in 500 s, because the paid/offer states of the fixed sites
explode). Instead: over every 8-site parent word p (p[0] = 1 so site 0 is a cut), with the
parent pairs that Smart LTR pays reading p under full 1110 offers, take the fair 16-site
class (both ends unknown, as at 00:50) and compute Smart LTR's worst cost. Any parent where
Smart LTR's worst exceeds 3W/4 = 12 is then solved exactly (tile_minimax `minimax`, fair
class). A minimax of 13 would be a small case where every reader is forced above 3/4 per
site at one level; a minimax of 12 means Smart LTR's overshoot there is avoidable.
"""
from itertools import product
from multiprocessing import Pool
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
TM = run_path(str(PROBES / "exchange-seat-a/tile-minimax/tile_minimax.py"))
TM["setup"].__globals__["FREE_CUT"] = "both"


def smart_paid(word, base):
    W = len(word)
    o = lambda k: 0 if k < 0 else (1 if k >= W else word[k])
    eligible, disclosed, paid, f, calls = set(base), set(), set(), 0, 0
    while f < W:
        if f + 1 < W and f + 1 not in disclosed and f + 1 in eligible and f + 1 not in paid:
            j = f + 1
        elif f in eligible and f not in paid:
            j = f
        else:
            j = f - 1
        if j not in eligible or j in paid:
            return None, None
        nb = j + (1 if o(j) else -1)
        rec = {j} | ({nb} if 0 <= nb < W and o(nb) != o(j) else set())
        paid |= rec; eligible.add(max(rec) + 1); disclosed |= {j, nb}; calls += 1
        while f in disclosed:
            f += 1
    return calls, paid


def screen(p):
    gp_base = {j for j in range(9) if int("1110"[(j // 2) % 4]) == j % 2} | {0}
    calls8, paid8 = smart_paid(p, gp_base)
    if paid8 is None:
        return None
    base16 = {j for j in range(17) if p[(j // 2) % 8] == j % 2 and (j // 2) % 8 in paid8} | {0}
    worst, failed = 0, 0
    for w in product((0, 1), repeat=16):
        c, _ = smart_paid(w, base16)
        if c is None:
            failed += 1
        else:
            worst = max(worst, c)
    return p, calls8, sorted(paid8), worst, failed


if __name__ == "__main__":
    parents = [p for p in product((0, 1), repeat=8) if p[0] == 1]
    with Pool() as pool:
        rows = [r for r in pool.map(screen, parents) if r]
    over = [r for r in rows if r[3] > 12]
    print(f"{len(rows)} of {len(parents)} parents readable by Smart LTR; "
          f"Smart LTR's worst over the fair 16-site class: max {max(r[3] for r in rows)}, "
          f"parents with worst > 12: {len(over)}")
    for p, c8, paid8, worst, failed in sorted(over, key=lambda r: -r[3])[:6]:
        print(f"  parent {''.join(map(str, p))} (Smart LTR {c8} calls, pays {paid8}): Smart LTR worst {worst}"
              f"{'' if not failed else f', {failed} words unreadable by the tile rule'}", flush=True)
    import time
    for p, c8, paid8, worst, failed in sorted(over, key=lambda r: -r[3])[:2]:
        t = time.time()
        d, n = TM["minimax"]("".join(map(str, p)), set(paid8), 16)
        print(f"  exact fair minimax for parent {''.join(map(str, p))}: {d}  (Smart LTR worst {worst}; {time.time()-t:.0f}s)", flush=True)
