"""18:25Z: winner-phase rounds (simultaneous maximal common-target / common-source runs at every corner, roles kept
consistent) against random-bipartition stretch rounds, on itinerary bands; and the tier family across k."""

import sys, random, io, contextlib
import os

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from phase_rounds import run as prun

with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import recompression_check as rc
    from binary_family_check import Lk
from minimal_stratum_chain_check import family, perm_of

cases = {}
for m in (2, 5, 12, 20):
    k, b = family(m)
    p = perm_of(b)
    lab = [None] * len(p)
    order = {i: r for r, i in enumerate(sorted(b, key=lambda i: b[i].top))}
    for i, x in b.items():
        for j in range(x.width):
            lab[x.top + j] = order[i]
    cases[f"min-stratum k={k}"] = (p, lab)
for M in (16, 64):
    cases[f"two-storey M={M}"] = oc.perm_input(oc.two_storey(M))
for k in (8, 16):
    cases[f"tiers k={k}"] = oc.tier_double(k)
cases["L_25"] = oc.bwt_input(Lk(25))
cases["rotation k=21"] = oc.bwt_input(oc.rotation(21))
C = rc.corpus()
for name in ("random binary 800", "Thue-Morse 1024", "journal text 2500", "periodic+noise 1500"):
    cases[name] = oc.bwt_input(C[name])
if __name__ == "__main__":
    print(
        f"{'case':20s} {'n':>5s} {'r':>5s} {'floor':>5s} | stretch: R sumd/r maxd/r prods | phase: R sumd/r maxd/r prods fb"
    )
    for name, (p, lab) in cases.items():
        r = max(lab) + 1
        s = oc.run(p, lab, "itin", "stretch", random.Random(9))
        ph = prun(p, lab, "itin")
        print(
            f"{name:20s} {len(p):5d} {r:5d} {oc.floor_r2(p, lab):5d} | {s['R']:4d} {sum(s['D']) / r:6.2f} {max(s['D']) / r:5.2f} {s['prods']:5d} | {ph['R']:4d} {sum(ph['D']) / r:6.2f} {max(ph['D']) / r:5.2f} {ph['prods']:5d} {ph['fb']:2d}",
            flush=True,
        )

    # the tier family across k
    for k in (4, 8, 12, 16, 24, 32):
        p, lab = oc.tier_double(k)
        r = max(lab) + 1
        ph = prun(p, lab, "itin")
        s = oc.run(p, lab, "itin", "stretch", random.Random(9))
        print(
            f"tiers k={k:2d} n={len(p):5d} r={r:3d}: phase R={ph['R']:3d} prods={ph['prods']:4d} sumd/r={sum(ph['D']) / r:6.2f} | stretch R={s['R']:3d} prods={s['prods']:4d} sumd/r={sum(s['D']) / r:6.2f}",
            flush=True,
        )
