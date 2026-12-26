"""Yield of K=2 parity skip when the composition is FUSED into Open's byte-major wiring (no separate sweep).

When wiring writes a literal source x (bucket a = F[x]), the successor y's link is final only if y's own
wiring byte F[y] was processed earlier. Byte-ascending wiring: compose iff F[y] < F[x]; byte-descending:
iff F[y] > F[x]; plus y plain (not already composite), y not an anchor / p. Same-byte pairs (F[y] == F[x])
are left plain (their order inside one byte pass depends on band order). Also: bipartite reference (L249
shape) is not recomputed here.

Also counts the in-place post-wire sweep again for comparison (must equal locality.py J_inplace/dead_inplace).
Usage: python3 fused.py [x1|distinct] ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402
from replay import build, N_ANCH  # noqa: E402


def walk_dead(m, J, dt):
    dead = 0
    k = 0
    while k < m:
        if J[dt[k]]:
            dead += 1
            k += 2
        else:
            k += 1
    return dead


def one(i, sset):
    b = B.load(i, sset)
    m, nxt, wl, tt, Fb, root = build(b)
    lit = wl == 1
    at = [(root + j * m // N_ANCH) % m for j in range(N_ANCH)]
    tag = np.zeros(m, bool)
    tag[at] = True
    tag[root] = True
    dt = np.argsort(tt)                      # D in tour (time) order
    out = dict(id=i, m=m, lit=int(lit.sum()))
    srcs = np.flatnonzero(lit & ~tag)        # increasing D
    for name, rule, order in (("sweep", None, srcs),
                              ("fused_asc", lambda a, c: c < a, srcs),
                              ("fused_desc", lambda a, c: c > a, None)):
        if order is None:                    # byte-descending, D ascending inside a byte
            order = srcs[np.lexsort((srcs, -Fb[srcs]))]
        plain = lit & ~tag
        J = np.zeros(m, bool)
        for x in order.tolist():
            y = nxt[x]
            if plain[y] and (rule is None or rule(Fb[x], Fb[y])):
                J[x] = True
                plain[x] = False
        out[name] = [int(J.sum()), walk_dead(m, J, dt)]
    return out


if __name__ == "__main__":
    args = sys.argv[1:]
    sset = "x1"
    if args and args[0] in ("x1", "distinct"):
        sset = args.pop(0)
    for a in args:
        print(json.dumps(one(int(a), sset)), flush=True)
