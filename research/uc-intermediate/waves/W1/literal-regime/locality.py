"""Locality census for the literal regime (E0 counts on captures + a deterministic LRU line model).

For each TRAIN block it reconstructs Open's retained set R, D-ranks (row order), links psi_R, the 96-anchor
12-lane chase schedule (out_tail_tour.rs:967-1060, 1606-1725 as mapped in map/open-route.md s2.7/s5), and:

 A. Chase hop locality: each hop loads links[x] (4 B, 16 per 64 B line) for the visited row x. A fully
    associative LRU of 512 lines (32 KiB) and 4096 lines (256 KiB) classifies every load L1 / L2 / L2-miss.
    Attributed to the visited row's class: literal w=1, literal w>=2 (own thin-run width), non-literal.
 B. Composition locality: the K=2 composite J(x) = psi_R(psi_R(x)) needs the link of y = psi_R(x) for every
    literal x with a literal y. In wiring order (target byte a, then queue order = D order of y) the gather
    loads links[y]. Same LRU classes, attributed to y's class (the row whose visit the composite removes).
 C. K=2 walk-parity census: J on every literal x whose successor y is literal, y not an anchor and not p
    (R1 skip-wiring with W0 = 1, i.e. width-1 runs included). Dead (skipped) visits by class.
 D. Bigram pieces: along each queue a in k order, maximal runs of literal links with equal target F byte.

Oracle use: sa (via b.tour) places visits in time for the chase schedule and the parity census only.
Usage: python3 locality.py ID [ID ...]  -> one JSON line per block
"""
import json
import sys
from collections import OrderedDict

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402

L1_LINES, L2_LINES = 512, 4096
LANES, QUANTUM, ANCHORS = 12, 32, 96


class LRU2:
    def __init__(self):
        self.l1 = OrderedDict()
        self.l2 = OrderedDict()

    def access(self, line):
        lvl = 2
        if line in self.l2:
            lvl = 1
            self.l2.move_to_end(line)
        else:
            self.l2[line] = None
            if len(self.l2) > L2_LINES:
                self.l2.popitem(last=False)
        if line in self.l1:
            lvl = 0
            self.l1.move_to_end(line)
        else:
            self.l1[line] = None
            if len(self.l1) > L1_LINES:
                self.l1.popitem(last=False)
        return lvl


def structures(b):
    mask = b.open_retained()
    srt = np.flatnonzero(mask)                    # retained rows in row order; D-rank = index
    m = len(srt)
    D = np.full(b.n, -1, np.int64)
    D[srt] = np.arange(m)
    rows, t, lens = b.tour(mask)                  # tour order
    dt = D[rows]                                  # D-ranks in tour order
    nxt = np.empty(m, np.int64)
    nxt[dt] = np.roll(dt, -1)                     # psi_R in D space
    wl = np.empty(m, np.int64)
    wl[dt] = lens                                 # return-word length per D
    st, ln, _ = b.runs()
    w_row = np.repeat(ln, ln)
    wown = w_row[srt]                             # own L-run width per D
    Lb = b.L[srt].astype(np.int64)                # L byte per D
    F = b.F()
    Fb = F[srt].astype(np.int64)                  # F byte per D
    root = int(D[b.p])
    return dict(m=m, srt=srt, dt=dt, nxt=nxt, wl=wl, wown=wown, Lb=Lb, Fb=Fb, root=root, tpos=np.argsort(dt))


def classify(s):
    lit = s["wl"] == 1
    c = np.where(lit, np.where(s["wown"] == 1, 0, 1), 2)  # 0 lit w1, 1 lit w>=2, 2 non-literal
    return lit, c


def chase_order(s):
    """D-ranks loaded by Open's chase, in issue order (lane-interleaved quanta)."""
    m, dt, root = s["m"], s["dt"], s["root"]
    at = [(root + i * m // ANCHORS) % m for i in range(ANCHORS)]
    pos = np.empty(m, np.int64)
    pos[dt] = np.arange(m)                        # tour position of each D
    apos = sorted(int(pos[a]) for a in at)
    nxt_anchor = {}
    for i, a in enumerate(apos):
        nxt_anchor[a] = apos[(i + 1) % len(apos)]
    segs = []                                     # segment i: tour positions [pos(at[i]), next anchor)
    for a in at:
        p0 = int(pos[a])
        p1 = nxt_anchor[p0]
        if p1 <= p0:
            p1 += m
        segs.append((p0, p1))
    # lanes: lane k starts segment k; next unstarted segment to the first lane that finishes
    nexts = LANES
    lane = [[segs[k][0], segs[k][1]] for k in range(LANES)]
    alive = [True] * LANES
    order = []
    while any(alive):
        for step in range(QUANTUM):
            for k in range(LANES):
                if alive[k] and lane[k][0] < lane[k][1]:
                    order.append(dt[lane[k][0] % m])
                    lane[k][0] += 1
        for k in range(LANES):
            if alive[k] and lane[k][0] >= lane[k][1]:
                if nexts < ANCHORS:
                    lane[k] = [segs[nexts][0], segs[nexts][1]]
                    nexts += 1
                else:
                    alive[k] = False
    return np.array(order, np.int64), set(at)


SSET = "x1"


def one(i):
    b = B.load(i, SSET)
    s = structures(b)
    m = s["m"]
    lit, c = classify(s)
    nxt = s["nxt"]
    out = dict(id=i, m=m, cls=np.bincount(c, minlength=3).tolist())
    # A. chase hop locality
    order, anchors = chase_order(s)
    assert len(order) == m
    lru = LRU2()
    A = np.zeros((3, 3), np.int64)
    for x in order.tolist():
        A[c[x], lru.access(x >> 4)] += 1
    out["chase"] = A.tolist()
    # C. K=2 parity census (skippable y: literal, not anchor, not p's D)
    skip = lit.copy()
    skip[list(anchors)] = False
    skip[s["root"]] = False
    J = lit & skip[nxt]                           # x literal and its successor skippable
    dead = np.zeros(m, bool)
    # walk from root in tour order; a visited x with J jumps over nxt[x]
    dt = s["dt"]
    k = 0
    while k < m:
        x = dt[k]
        if J[x]:
            dead[dt[(k + 1) % m]] = True
            k += 2
        else:
            k += 1
    out["J_rows"] = int(J.sum())
    out["dead"] = np.bincount(c[dead], minlength=3).tolist()
    # B. composition gather locality in wiring order (byte a = L[y], then D order of y), for J rows only
    ys = nxt[J]                                   # y for each J source x
    o = np.lexsort((ys, s["Lb"][ys]))
    lru = LRU2()
    Bm = np.zeros((3, 3), np.int64)
    for y in ys[o].tolist():
        Bm[c[y], lru.access(y >> 4)] += 1
    out["compose"] = Bm.tolist()
    # D. bigram pieces: J sources in wiring order (a, D(y)); piece = maximal run of equal (a, F[y]) with
    # consecutive queue positions. Count distinct (a, F[y]) pairs and runs.
    a_ = s["Lb"][ys][o]
    fb = s["Fb"][ys][o]
    key = a_ * 256 + fb
    out["bigram_pairs"] = int(len(np.unique(key)))
    out["bigram_runs"] = int(1 + np.count_nonzero(np.diff(key)))
    # E. in-place realisation: one pass over literal sources x in increasing D (= wiring's byte-major k order
    # restricted to literal bands); J(x) is written iff, at that moment, y's link is still a plain literal
    # (code < 256) and y is not an anchor / p. A y whose link was already overwritten by J(y) reads as a
    # composite (code >= 256) and x keeps its plain link. Then the walk from p decides the dead set.
    litsrc = np.flatnonzero(lit)                  # increasing D
    plain = lit.copy()
    plain[list(anchors)] = False
    plain[s["root"]] = False
    Jip = np.zeros(m, bool)
    anch = np.zeros(m, bool); anch[list(anchors)] = True; anch[s["root"]] = True
    for x in litsrc.tolist():
        if anch[x]:
            continue                              # anchors keep plain links (sentinel during the pass)
        y = nxt[x]
        if plain[y]:
            Jip[x] = True
            plain[x] = False                      # x now holds a composite
    deadip = np.zeros(m, bool)
    k = 0
    while k < m:
        x = dt[k]
        if Jip[x]:
            deadip[dt[(k + 1) % m]] = True
            k += 2
        else:
            k += 1
    out["J_inplace"] = int(Jip.sum())
    out["dead_inplace"] = np.bincount(c[deadip], minlength=3).tolist()
    # G. gather locality of the in-place sweep (increasing D of x == wiring order (a, D(y))):
    #    G_all: every non-anchor literal x gathers links[y]; G_J: only the J writers (cmov-to-dummy variant).
    lru = LRU2()
    Ga = np.zeros((3, 3), np.int64)
    srcs = litsrc[~anch[litsrc]]
    for y in nxt[srcs].tolist():
        Ga[c[y], lru.access(y >> 4)] += 1
    out["gather_inplace_all"] = Ga.tolist()
    lru = LRU2()
    Gj = np.zeros((3, 3), np.int64)
    for y in nxt[np.flatnonzero(Jip)].tolist():
        Gj[c[y], lru.access(y >> 4)] += 1
    out["gather_inplace_J"] = Gj.tolist()
    # in-place bigram pairs (codes actually allocated)
    yj = nxt[np.flatnonzero(Jip)]
    out["pairs_inplace"] = int(len(np.unique(s["Lb"][yj] * 256 + s["Fb"][yj])))
    # H. in-place with W0 = 2 (y skippable only if its own L-run has width >= 2), same sweep
    plain2 = lit & (s["wown"] >= 2) & ~anch
    Jw = np.zeros(m, bool)
    for x in litsrc.tolist():
        if anch[x]:
            continue
        y = nxt[x]
        if plain2[y]:
            Jw[x] = True
            plain2[x] = False
    deadw = np.zeros(m, bool)
    k = 0
    while k < m:
        x = dt[k]
        if Jw[x]:
            deadw[dt[(k + 1) % m]] = True
            k += 2
        else:
            k += 1
    out["J_inplace_w2"] = int(Jw.sum())
    out["dead_inplace_w2"] = np.bincount(c[deadw], minlength=3).tolist()
    # dead visits by streak position class: does the parity remove interior streak rows evenly?
    # chase hops removed are the dead rows; report dead rows whose own tour predecessor is literal (always true)
    # and the anchor/p exclusion count
    out["anchors_literal"] = int(lit[list(anchors)].sum())
    # F. short-word variant: x with a 2..15 B word whose successor y is a skippable literal -> composite
    # word(x) ++ F[y] (<= 16 B inline). Pieces = (x's maximal band, F[y]) runs; counted as distinct
    # (wordstart-time-equivalence is not needed: Open gives every short band its own code, so pieces are
    # counted per (band, F[y]) with bands from census/bands.py semantics approximated by (word length, a, F[y]) runs)
    sw = (s["wl"] >= 2) & (s["wl"] <= 15) & skip[nxt]
    out["J_short"] = int(sw.sum())
    J2 = J | sw
    dead2 = np.zeros(m, bool)
    k = 0
    while k < m:
        x = dt[k]
        if J2[x]:
            dead2[dt[(k + 1) % m]] = True
            k += 2
        else:
            k += 1
    out["dead_with_short"] = np.bincount(c[dead2], minlength=3).tolist()
    return out


if __name__ == "__main__":
    args = sys.argv[1:]
    if args and args[0] in ("x1", "distinct"):
        SSET = args.pop(0)
    for a in args:
        print(json.dumps(one(int(a))), flush=True)
