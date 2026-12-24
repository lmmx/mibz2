"""18:25Z: ChatGPT's minimal-stratum chain (k = 4m+1 singletons then one band of width k+1; bottom: wide band first, singleton
order Q = F^{-1} R). Single cycle, reduced, kappa = 1 with one zero of order k-1, connections of length <= 2, free closure
complete with linear synchronous depth; itinerary-band recompression rounds under the stretch, c >= 1 and full policies."""

import sys, random, collections, io, contextlib
import os

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from exchange_strata import *
from connection_spectrum_check import structure
from wake_rule_check import is_free, closure_global
from rotation_family_check import free_rounds
from horn_zero_payment_check import static_marks

with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc


def family(m):
    k = 4 * m + 1
    cyc = list(range(0, k, 2)) + list(range(k - 2, 0, -2))
    F = {cyc[i]: cyc[(i + 1) % k] for i in range(k)}
    pos = {s: (F[s] - 1) % k for s in range(k)}
    bands = {s: Band(s, k + 1 + pos[s], 1) for s in range(k)}
    bands[k] = Band(k, 0, k + 1)
    return k, bands


if __name__ == "__main__":
    print(
        " m   k   n   d | cycle reduced kappa orders | spectrum<=2 | closure free? sync free rounds LFP rounds | itin stretch R  c1 R | full R"
    )
    for m in (2, 3, 5, 8, 12, 20):
        k, b = family(m)
        p = perm_of(b)
        n = len(p)
        cls, orders = tau_classes(b)
        L = [len(c) for c in structure(b)[3].values()]
        g = dict(b)
        closure_global(g)
        ok, _, hr, _ = static_marks(b, n)
        fr = free_rounds(dict(b))
        lab = [None] * n
        for i, x in b.items():
            for j in range(x.width):
                lab[x.top + j] = i
        # labels as original bands in top order
        order = {i: r for r, i in enumerate(sorted(b, key=lambda i: b[i].top))}
        lab = [order[l] for l in lab]
        s = oc.run(p, lab, "itin", "stretch", random.Random(9))
        c = oc.run(p, lab, "itin", "c1", random.Random(9))
        f = oc.run(p, lab, "itin", "full", random.Random(9))
        print(
            f"{m:2d} {k:3d} {n:3d} {len(b):3d} | {str(single_cycle(p)):5s} {str(reduced(b)):5s} {len(cls):3d} {sorted(orders)} | {max(L) <= 2} | {str(len(g) == 1 and ok):5s} {fr:6d} {hr:6d} | {s['R']:4d} {c['R']:4d} | {f['R']:4d}"
        )
