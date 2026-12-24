"""Break-even TILE for the inventor's PURE space-tracked LP (lpbound2, imported read-only) at body = 99.60,
and pure/hybrid bodies at a links-hop + break-bitmap tile (TILE = (chase 1.433 + wire 0.338 + spell 1.729 + bitmap
probe 1.33)/2 = 2.415)."""
import sys, time
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
import lpbound2 as L2, lpbound3 as L3
t0 = time.time()
for PIECE, V in ((15.0, 2.451), (5.92, 1.19)):
    lo, hi = 1.0, 2.84
    for _ in range(9):
        mid = (lo + hi) / 2
        if L2.solve(mid, PIECE, V)["body"] < 99.6: lo = mid
        else: hi = mid
    print(f"pure LP break-even TILE at PIECE {PIECE}, V {V}: {hi:.3f} ns/tile  ({time.time()-t0:.0f}s)", flush=True)
T = (1.433 + 0.338 + 1.729 + 1.33) / 2
print(f"TILE {T:.3f}: pure body {L2.solve(T, 15.0, 2.451)['body']}  hybrid body {L3.solve(T, 15.0, 3.162)['body']}", flush=True)
