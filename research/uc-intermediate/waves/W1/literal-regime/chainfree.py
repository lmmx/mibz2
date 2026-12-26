"""Chain-free K=2 literal skip orders (new operation for body B2), E0 census + LRU line locality.

Post-edited_length sweep over literal sources x (link code < 256), never over anchors / p, composing
J(x) = code(F[x], F[y]) | psi_R(y) for y = psi_R(x) only if y has ALREADY been decided plain in the sweep
(chain-free rule). Then no composite is ever skipped (J/dead = 1, every gather that composes is used), and
the dead set is fixed by the sweep, not by the walk parity.

Orders (a = F[x], b = F[y]; within a byte the sweep runs in increasing D, i.e. increasing y):
  asc   : bytes ascending,  candidates b < a   (y < ret_start[a]: a prefix of each byte's literal sources)
  desc  : bytes descending, candidates b > a   (y >= ret_start[a+1]: a suffix of each byte's literal sources)
  dasc  : D ascending,  candidates D(y) < D(x) (asc plus same-byte pairs below x)
  ddesc : D descending, candidates D(y) > D(x) (desc plus same-byte pairs above x)
  asc+desc : asc pass, then a desc pass over still-plain x whose y is still plain (NOT chain-free; for contrast)

Per order: candidates (= gathers: literal non-tagged x satisfying the order predicate), J, dead (from the
segment walk), pairs (distinct (a, b) codes, allocated sequentially), candidate-band count (maximal runs of
consecutive candidate sources in sweep order whose y are consecutive queue positions are not needed; we count
Open-style literal bands touched = distinct (a, band) approximated by runs of consecutive D among candidates),
and LRU line locality of the candidate gathers in sweep order.

Usage: python3 chainfree.py [x1|distinct] ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/waves/W1/literal-regime")
import blocks as B  # noqa: E402
from replay import build, N_ANCH  # noqa: E402
from locality import LRU2  # noqa: E402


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
    st, ln, _ = b.runs()
    mask = b.open_retained()
    srt = np.flatnonzero(mask)
    wown = np.repeat(ln, ln)[srt]
    lit = wl == 1
    cls = np.where(lit, np.where(wown == 1, 0, 1), 2)
    at = [(root + j * m // N_ANCH) % m for j in range(N_ANCH)]
    tag = np.zeros(m, bool)
    tag[at] = True
    tag[root] = True
    dt = np.argsort(tt)
    srcs = np.flatnonzero(lit & ~tag)            # increasing D
    Dx = np.arange(m)
    orders = {
        "asc": (srcs, lambda x, y: Fb[y] < Fb[x]),
        "desc": (srcs[np.lexsort((srcs, -Fb[srcs]))], lambda x, y: Fb[y] > Fb[x]),
        "dasc": (srcs, lambda x, y: y < x),
        "ddesc": (srcs[::-1], lambda x, y: y > x),
    }
    out = dict(id=i, m=m, lit=int(lit.sum()))
    for name, (order, pred) in orders.items():
        plain = lit & ~tag
        decided = np.zeros(m, bool)              # y's decision is final (processed, or never a source)
        decided[~(lit & ~tag)] = True            # non-literal / tagged rows never compose
        J = np.zeros(m, bool)
        cand = []
        for x in order.tolist():
            y = int(nxt[x])
            if pred(x, y):
                cand.append(x)
                if plain[y] and decided[y]:
                    J[x] = True
                    plain[x] = False
            decided[x] = True
        cand = np.array(cand, np.int64)
        ys = nxt[cand]
        lru = LRU2()
        G = np.zeros((3, 3), np.int64)
        for y in ys.tolist():
            G[cls[y], lru.access(y >> 4)] += 1
        jx = np.flatnonzero(J)
        pairs = len(np.unique(Fb[jx] * 256 + Fb[nxt[jx]]))
        # candidate regions: maximal runs of consecutive D among candidates (sweep touches only these rows)
        cs = np.sort(cand)
        regions = int(1 + np.count_nonzero(np.diff(cs) != 1)) if len(cs) else 0
        dead = walk_dead(m, J, dt)
        out[name] = dict(cand=int(len(cand)), J=int(J.sum()), dead=int(dead), pairs=int(pairs), regions=regions,
                         gather=G.tolist(), dead_cls=np.bincount(cls[nxt[jx]], minlength=3).tolist())
    # contrast: asc then desc (second pass composes x still plain with y still plain, b > a)
    plain = lit & ~tag
    J = np.zeros(m, bool)
    for x in srcs.tolist():
        y = int(nxt[x])
        if Fb[y] < Fb[x] and plain[y]:
            J[x] = True
            plain[x] = False
    for x in srcs[np.lexsort((srcs, -Fb[srcs]))].tolist():
        y = int(nxt[x])
        if Fb[y] > Fb[x] and plain[y] and plain[x] and not J[x]:
            J[x] = True
            plain[x] = False
    out["asc+desc"] = dict(J=int(J.sum()), dead=int(walk_dead(m, J, dt)))
    return out


if __name__ == "__main__":
    args = sys.argv[1:]
    sset = "x1"
    if args and args[0] in ("x1", "distinct"):
        sset = args.pop(0)
    for a in args:
        print(json.dumps(one(int(a), sset)), flush=True)
