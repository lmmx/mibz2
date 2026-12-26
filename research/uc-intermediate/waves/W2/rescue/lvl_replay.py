"""W2 rescue critic: does a level-synchronous (breadth-first) schedule of the SPI forward walk change the
record-table residency of the run-id-direct walk, against the depth-first schedule that spi-forest-kernel measured?

E0 counts plus a deterministic cache replay (LRU, i9 geometry), TRAIN blocks only.  The walk is exactly
spi-forest-kernel/census.py's forward trie walk (same cells, same events); only the processing ORDER differs:
  dfs : the census's stack order (dfs2's order up to the chain fast path)
  bfs : FIFO over trie nodes, i.e. level-synchronous by trie depth
Layout K (the measured kernel's): each processed cell (k, a, w, o) reads rec[k] (8 B a run, row order of k) and,
for a multi run, the out-edges it scans (16 B an edge, stored per multi run in k order).
Layout F (RSF N2's form): one 16 B record per F-piece j, which is also the record of L-run oq[j]; a cell reads the
records J0_k.. it scans (one random line for a single run, a contiguous slice for a multi run) and nothing else.  Only these two tables are replayed: the frontier/stack,
path buffer and dictionary are not, so the absolute miss counts are a lower bound for both orders; the ratio
bfs/dfs is the quantity of interest.  Caches: L1 32768,8,64 and L2 262144,4,64 (the E1 LL geometry), LRU,
non-inclusive model (an access that misses L1 is looked up in L2).

usage: python3 lvl_replay.py ID [ID ...]   (x1 TRAIN ids only; one JSON line a block)
"""
from __future__ import annotations

import collections
import json
import sys

import numpy as np

ROOT = __file__.rsplit("/waves/", 1)[0]
sys.path.insert(0, ROOT + "/tools")
sys.path.insert(0, ROOT + "/waves/W2/spi-forest-kernel")
import blocks as B  # noqa: E402
from census import lf_starts  # noqa: E402


class Cache:
    def __init__(self, size, ways, line=64):
        self.sets = size // (ways * line)
        self.ways = ways
        self.line = line
        self.s = [[] for _ in range(self.sets)]

    def access(self, addr):
        ln = addr // self.line
        st = self.s[ln % self.sets]
        tag = ln // self.sets
        if tag in st:
            st.remove(tag)
            st.append(tag)
            return True
        st.append(tag)
        if len(st) > self.ways:
            st.pop(0)
        return False


def walk(b, sep, order, layout="K"):
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    st = st.astype(np.int64); ln = ln.astype(np.int64); by = by.astype(np.int64)
    r = len(st)
    lfst = lf_starts(L, st, ln, by)
    oq = np.argsort(lfst, kind="stable")
    q_st = lfst[oq]
    J0 = np.searchsorted(q_st, st, side="right") - 1
    J1 = np.searchsorted(q_st, st + ln - 1, side="right") - 1
    deg = J1 - J0 + 1
    eoff = np.cumsum(np.where(deg > 1, deg, 0)) - np.where(deg > 1, deg, 0)
    kp = int(np.searchsorted(st, p, side="right") - 1)
    p_extra = int(by[kp]) != sep
    sep_run = by == sep
    xb = np.cumsum(np.where(sep_run, ln, 0)) - np.where(sep_run, ln, 0)
    st_l, ln_l, by_l = st.tolist(), ln.tolist(), by.tolist()
    J0_l, J1_l, deg_l, eoff_l = J0.tolist(), J1.tolist(), deg.tolist(), eoff.tolist()
    q_st_l = q_st.tolist(); q_ln_l = ln[oq].tolist(); q_k_l = oq.tolist()
    REC, EDG = 0, 1 << 30
    L1, L2 = Cache(32768, 8), Cache(262144, 4)
    c = dict(events=0, cells=0, acc=0, l1m=0, l2m=0, single=0, multi=0, edge_reads=0, levels=0, max_level=0)
    cells0 = [(k, st_l[k], ln_l[k], 0) for k in np.flatnonzero(sep_run).tolist()]
    if p_extra:
        cells0.append((kp, p, 1, 0))
    cells0.sort(key=lambda t: t[1])
    work = collections.deque([(0, cells0)])
    depth_seen = set()

    def touch(addr):
        c["acc"] += 1
        if not L1.access(addr):
            c["l1m"] += 1
            if not L2.access(addr):
                c["l2m"] += 1

    while work:
        d, cells = work.pop() if order == "dfs" else work.popleft()
        depth_seen.add(d)
        children = []
        for (k, a, w, o) in cells:
            c["cells"] += 1
            j = J0_l[k]; jend = J1_l[k]
            if layout == "K":
                touch(REC + 8 * k)
            multi = deg_l[k] > 1
            c["multi" if multi else "single"] += 1
            e_hi = a + w
            while True:
                if layout == "F":
                    touch(REC + 16 * j)      # F-indexed record j = F-piece j and L-run oq[j]: one table
                    c["edge_reads"] += 1
                elif multi:
                    touch(EDG + 16 * (eoff_l[k] + (j - J0_l[k])))
                    c["edge_reads"] += 1
                qs = q_st_l[j]; qe = qs + q_ln_l[j]
                if qe <= a:
                    j += 1
                    continue
                lo = a if a > qs else qs
                hi = e_hi if e_hi < qe else qe
                k2 = q_k_l[j]
                children.append((by_l[k2], k2, st_l[k2] + (lo - qs), hi - lo, o + (lo - a)))
                if qe >= e_hi or j == jend:
                    break
                j += 1
        c["events"] += len(children)
        groups = []
        i = 0
        while i < len(children):
            bb = children[i][0]; jx = i
            while jx < len(children) and children[jx][0] == bb:
                jx += 1
            groups.append((bb, children[i:jx])); i = jx
        seq = reversed(groups) if order == "dfs" else groups
        for bb, g in seq:
            cont = [(t[1], t[2], t[3], t[4]) for t in g
                    if bb != sep and not (p_extra and t[1] == kp and t[2] <= p < t[2] + t[3])]
            # p landing: split exactly as census.py does (the p cell is final; the rest continues)
            if p_extra and bb != sep:
                cont = []
                for t in g:
                    _, k2, a2, w2, o2 = t
                    if k2 == kp and a2 <= p < a2 + w2:
                        if a2 < p:
                            cont.append((k2, a2, p - a2, o2))
                        if p + 1 < a2 + w2:
                            cont.append((k2, p + 1, a2 + w2 - p - 1, o2 + (p - a2) + 1))
                    else:
                        cont.append((k2, a2, w2, o2))
            if cont:
                work.append((d + 1, cont))
    c["levels"] = len(depth_seen); c["max_level"] = max(depth_seen)
    c["r"] = r
    return c


if __name__ == "__main__":
    tr, _ = B.split("x1")
    for i in map(int, sys.argv[1:]):
        assert i in tr, "rescue critic: TRAIN only"
        b = B.load(i, "x1")
        out = dict(id=i)
        for order, layout in (("dfs", "K"), ("bfs", "K"), ("dfs", "F"), ("bfs", "F")):
            c = walk(b, ord(","), order, layout)
            out[order + "_" + layout] = dict(events=c["events"], cells=c["cells"], events_r=c["events"] / c["r"],
                              single=c["single"], multi=c["multi"], edge_reads=c["edge_reads"],
                              l1m_ev=c["l1m"] / c["cells"], l2m_ev=c["l2m"] / c["cells"],
                              acc_ev=c["acc"] / c["cells"], levels=c["levels"], max_level=c["max_level"])
            out["r"] = c["r"]
        print(json.dumps(out), flush=True)
