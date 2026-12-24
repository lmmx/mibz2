#!/usr/bin/env python3
"""rlc_census.py (climb b, seed-words pick 2a `rankcut-level-composition`): the seed's kill test, build-free.

Counts, on the 16 shared captures, the work of the level-synchronous rank-cut composition of strips into bands
(root Strips->Bands) against #4010's nested composition and the shipped arena + elimination + seal.

Definitions (rows 0..n-1; strip s sends D_s = [from, from+w) to I_s = [to, to+w) by LF, a translation):
  * partition A (top):    strip domains D_s and maximal thin runs between them;
  * partition B (bottom): strip images I_s and maximal J runs (J = rows in no image);
  * a boundary b sits between rows b-1 and b. Inside a domain D_x it is a CUT iff the LF-translate of the row pair,
    followed while both rows stay in one domain, is split by partition A (different domains, or domain/thin).
    Both rows thin = no cut. Resolved exactly by pointer jumping over all n boundaries.
  * the flat pieces ("cells") of D_s are D_s cut at its CUT boundaries; the global cell partition is all domain
    cells plus the thin runs. A cell's level is its rows' LF-distance to the first thin row (word length in strips).
  * bands = maximal J runs, split at F-bucket ends, intersected with the global cells (checked against production's
    `bands` for the x1 blocks: block-costs.tsv).
  * container: I_s inside one domain D_x (parent x); thin-only; straddle. Strip dependency graph s -> x for every
    domain overlapping I_s: strongly connected components (strip-level cycles).
  * #4010 nested census: an exact port of synth-operation-holes/census/src/bin/nested.rs (solve/cut/entry hops),
    giving nodes, compositions, strip and kid lookups, entry hops and nonliteral bands per block.

    python3 rlc_census.py            # all 16 blocks; writes out/rlc_census.json
    python3 rlc_census.py x1 1       # one block
"""
import bisect
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

COSTS = INV.parents[2] / "research/cost-map/results/block-costs.tsv"
sys.setrecursionlimit(1_000_000)


def costs():
    lines = COSTS.read_text().splitlines()
    hdr = lines[0].split("\t")
    return {int(r.split("\t")[0]): dict(zip(hdr, r.split("\t"))) for r in lines[1:]}


# ------------------------------------------------------------------------------------------------ geometry
def geometry(B):
    st = np.asarray(B.strips, dtype=np.int64)
    n = B.n
    frm, to, w, c = st[:, 0], st[:, 1], st[:, 2], st[:, 3]
    ns = len(st)
    dom = np.full(n, -1, np.int64)
    img = np.full(n, -1, np.int64)
    for i in range(ns):
        dom[frm[i]:frm[i] + w[i]] = i
        img[to[i]:to[i] + w[i]] = i
    thin = dom < 0
    J = img < 0
    return dict(st=st, n=n, ns=ns, frm=frm, to=to, w=w, c=c, dom=dom, img=img, thin=thin, J=J)


def classify(G):
    """inside / thin-only / straddle, container parent, strip-level dependency edges."""
    dom, to, w, ns = G["dom"], G["to"], G["w"], G["ns"]
    parent = np.full(ns, -1, np.int64)
    cls = np.zeros(ns, np.int64)          # 0 inside, 1 thin-only, 2 straddle
    deps = []                              # list of (s, x) for domains x overlapping I_s
    for s in range(ns):
        seg = dom[to[s]:to[s] + w[s]]
        u = np.unique(seg)
        if len(u) == 1 and u[0] >= 0:
            parent[s] = u[0]
        elif len(u) == 1 and u[0] < 0:
            cls[s] = 1
        else:
            cls[s] = 2
        for x in u.tolist():
            if x >= 0:
                deps.append((s, x))
    return parent, cls, deps


def forest_depth(parent):
    """depth of each strip in the container forest (roots 0)."""
    ns = len(parent)
    depth = np.full(ns, -1, np.int64)
    for s in range(ns):
        path = []
        x = s
        while x >= 0 and depth[x] < 0:
            path.append(x)
            x = parent[x]
        d = depth[x] if x >= 0 else -1
        for y in reversed(path):
            d += 1
            depth[y] = d
    return depth


def scc_sizes(ns, deps):
    """Tarjan (iterative) on the strip dependency graph; returns sorted sizes of SCCs with > 1 node or a self loop."""
    adj = [[] for _ in range(ns)]
    selfloop = set()
    for s, x in deps:
        adj[s].append(x)
        if s == x:
            selfloop.add(s)
    index = [0] * ns; low = [0] * ns; onst = [False] * ns; seen = [False] * ns
    st = []; out = []; idx = 0
    for root in range(ns):
        if seen[root]:
            continue
        work = [(root, 0)]
        while work:
            v, i = work.pop()
            if i == 0:
                seen[v] = True; index[v] = low[v] = idx; idx += 1; st.append(v); onst[v] = True
            recurse = False
            while i < len(adj[v]):
                u = adj[v][i]; i += 1
                if not seen[u]:
                    work.append((v, i)); work.append((u, 0)); recurse = True; break
                elif onst[u]:
                    low[v] = min(low[v], index[u])
            if recurse:
                continue
            if low[v] == index[v]:
                comp = []
                while True:
                    u = st.pop(); onst[u] = False; comp.append(u)
                    if u == v:
                        break
                if len(comp) > 1 or v in selfloop:
                    out.append(len(comp))
            if work:
                p = work[-1][0]
                low[p] = min(low[p], low[v])
    return sorted(out, reverse=True)


# ------------------------------------------------------------------------------------------------ flat cells
def cuts(G):
    """cut[b] for b in 1..n-1 (index b): True iff boundary b is a cell boundary of partition A refined by pieces."""
    dom, frm, to, n = G["dom"], G["frm"], G["to"], G["n"]
    left, right = dom[:-1], dom[1:]                      # boundary b = index b (1..n-1) -> arrays at b-1
    res = np.full(n, -1, np.int8)                         # res[b], b in 1..n-1
    ptr = np.arange(n, dtype=np.int64)
    b = np.arange(1, n)
    diff = left != right
    both_thin = (left < 0) & (right < 0)
    follow = (~diff) & (~both_thin)
    res[1:][diff] = 1
    res[1:][both_thin] = 0
    fb = b[follow]
    x = left[follow]
    ptr[fb] = fb - frm[x] + to[x]
    depth_rounds = 0
    unresolved = fb
    while len(unresolved):
        depth_rounds += 1
        r = res[ptr[unresolved]]
        ok = r >= 0
        res[unresolved[ok]] = r[ok]
        rem = unresolved[~ok]
        ptr[rem] = ptr[ptr[rem]]
        unresolved = rem
    return res, depth_rounds


def row_levels(B, G):
    """level[r] = LF-distance from r to the first thin row (0 for thin rows); src thin rank d[r]."""
    walk = np.asarray(B.walk, dtype=np.int64)
    n = G["n"]
    thin_w = G["thin"][walk]
    tp = np.flatnonzero(thin_w)                           # thin positions in walk order
    k = np.arange(n)
    j = np.searchsorted(tp, k, side="right") - 1
    srcpos = np.where(j >= 0, tp[np.maximum(j, 0)], tp[-1] - n)
    lev_w = k - srcpos
    level = np.empty(n, np.int64); level[walk] = lev_w
    drank = np.cumsum(G["thin"]) - 1
    src = walk[np.where(srcpos >= 0, srcpos, srcpos + n)]
    d = np.empty(n, np.int64); d[walk] = drank[src]
    return level, d


def flat_cells(B, G, res):
    n, ns, frm, w = G["n"], G["ns"], G["frm"], G["w"]
    level, d = row_levels(B, G)
    # cell starts: row 0, every CUT boundary
    start = np.zeros(n, bool); start[0] = True; start[1:] = res[1:] == 1
    dom = G["dom"]
    # interior cuts per strip
    cs = np.cumsum(start)
    cells_per_strip = (cs[frm + w - 1] - cs[frm]) + 1
    dom_cells = int(cells_per_strip.sum())
    thin_runs = int((start & G["thin"]).sum())
    # level of each domain cell
    cstart = np.flatnonzero(start & (dom >= 0))
    clevel = level[cstart]
    # bands: J rows, cut at cell starts, F-bucket ends, and J-run breaks
    J = G["J"]
    L = np.asarray(B.L)
    cnt = np.bincount(L, minlength=256)
    fstart = np.zeros(n, bool); fstart[np.concatenate([[0], np.cumsum(cnt)[:-1]])[cnt > 0]] = True
    jr = np.flatnonzero(J)
    brk = np.ones(len(jr), bool)
    brk[1:] = (jr[1:] != jr[:-1] + 1) | start[jr[1:]] | fstart[jr[1:]]
    bands = int(brk.sum())
    bands_lit = int((brk & G["thin"][jr]).sum())
    # band word length (levels) for non-literal bands
    bl = level[jr[brk]]
    # words: a cell's word = parent cell's word + its byte; distinct band words
    return dict(dom_cells=dom_cells, thin_runs=thin_runs, cells_per_strip=cells_per_strip, clevel=clevel,
                bands=bands, bands_lit=bands_lit, band_levels=bl, level=level, d=d, start=start)


# ------------------------------------------------------------------------------------------------ #4010 nested
class Nested:
    """Port of synth-operation-holes/census/src/bin/nested.rs (counts only)."""

    def __init__(self, G):
        self.G = G
        st = G["st"]
        self.ns = G["ns"]
        self.n = G["n"]
        self.sf = st[:, 0].tolist(); self.sw = st[:, 2].tolist(); self.sto = st[:, 1].tolist()
        self.ends = [f + ww for f, ww in zip(self.sf, self.sw)]
        # node: [at, w, disp, len, k0, k1, state]
        self.nodes = [[f, ww, t - f, 1, 0, 0, 0] for f, ww, t in zip(self.sf, self.sw, self.sto)]
        self.kids = []          # (at, w, node) node = -1 THIN
        self.compose = 0; self.look = 0; self.scan = 0; self.depth = {}

    def find(self, x):
        self.look += 1
        return bisect.bisect_right(self.ends, x)      # first strip with end > x

    def solve(self, i, level):
        nd = self.nodes[i]
        if nd[6] == 2:
            return
        assert nd[6] == 0, "cycle without a retained row"
        nd[6] = 1
        self.depth[level] = self.depth.get(level, 0) + 1
        y = nd[0] + nd[2]
        k = self.find(y)
        kf, ke = (self.sf[k], self.ends[k]) if k < self.ns else (self.n, self.n)
        w = nd[1]
        if kf <= y and y + w <= ke:
            self.solve(k, 0)
            q = self.nodes[k]
            nd[2] += q[2]; nd[3] += q[3]; self.compose += 1
            at = nd[0] + nd[2]
            host = q
            while True:
                ks = self.kids[host[4]:host[5]]
                h = bisect.bisect_right([c[0] + c[1] for c in ks], at)
                self.scan += 1
                c = ks[h]
                if at + w <= c[0] + c[1]:
                    if c[2] < 0:
                        s = len(self.kids)
                        self.kids.append((at, w, -1))
                        nd[4], nd[5], nd[6] = s, s + 1, 2
                        return
                    self.solve(c[2], level + 1)
                    q = self.nodes[c[2]]
                    nd[2] += q[2]; nd[3] += q[3]; self.compose += 1
                    at = nd[0] + nd[2]
                    host = q
                else:
                    lst = []
                    for cc in ks[h:]:
                        if cc[0] >= at + w:
                            break
                        lst.append(cc)
                    self.cut(i, at, w, lst)
                    return
        lst = []
        u = y
        while u < y + w:
            kf, ke = (self.sf[k], self.ends[k]) if k < self.ns else (self.n, self.n)
            if u < kf:
                lst.append((u, kf - u, -1)); u = kf
            else:
                lst.append((u, ke - u, k)); u = ke; k += 1
        self.cut(i, y, w, lst)

    def cut(self, i, at, w, lst):
        mine = []
        for (ca, cw, cn) in lst:
            lo, hi = max(ca, at), min(ca + cw, at + w)
            if cn < 0:
                mine.append((lo, hi - lo, -1)); continue
            q = self.nodes[cn]
            if q[0] == lo and q[1] == hi - lo:
                mine.append((lo, hi - lo, cn)); continue
            if cn < self.ns:
                disp, ln = self.sto[cn] - self.sf[cn], 1
            else:
                disp, ln = q[2], q[3]
            self.nodes.append([lo, hi - lo, disp, ln, 0, 0, 0])
            mine.append((lo, hi - lo, len(self.nodes) - 1))
        s = len(self.kids)
        self.kids.extend(mine)
        nd = self.nodes[i]
        nd[4], nd[5], nd[6] = s, len(self.kids), 2

    def run(self):
        G = self.G
        J = G["J"]
        work = []
        for j in range(self.ns):
            f, e = self.sf[j], self.ends[j]
            seg = J[f:e]
            if not seg.any():
                continue
            # maximal runs of J rows inside D_j
            x = np.flatnonzero(seg)
            br = np.flatnonzero(np.diff(x) != 1)
            starts = np.concatenate([[x[0]], x[br + 1]]) + f
            stops = np.concatenate([x[br], [x[-1]]]) + f + 1
            for a, z in zip(starts.tolist(), stops.tolist()):
                work.append((a, z - a, a, 0, j))
        entries = len(work)
        hops = bands = rows = 0
        while work:
            x, w, first, ln, node = work.pop()
            self.solve(node, 0)
            hops += 1
            q = self.nodes[node]
            y = x + q[2]
            for (ca, cw, cn) in self.kids[q[4]:q[5]]:
                lo, hi = max(ca, y), min(ca + cw, y + w)
                if lo >= hi:
                    continue
                if cn < 0:
                    bands += 1; rows += hi - lo
                else:
                    work.append((lo, hi - lo, first + (lo - y), ln + q[3], cn))
        return dict(entries=entries, nodes=len(self.nodes), compositions=self.compose, strip_lookups=self.look,
                    kid_lookups=self.scan, entry_hops=hops, nonliteral_bands=bands, nonliteral_rows=rows,
                    kids=len(self.kids), levels=[self.depth[k] for k in sorted(self.depth)])


# ------------------------------------------------------------------------------------------------ main
def run(b, C):
    B = load(b)
    G = geometry(B)
    parent, cls, deps = classify(G)
    fd = forest_depth(parent)
    sccs = scc_sizes(G["ns"], deps)
    res, rounds = cuts(G)
    F = flat_cells(B, G, res)
    N = Nested(G).run()
    row = dict(tag=f"{b[0]}-b{b[1]}", n=G["n"], m=int(G["thin"].sum()), ns=G["ns"],
               inside=int((parent >= 0).sum()), thin_only=int((cls == 1).sum()),
               straddle=int((cls == 2).sum()), dep_edges=len(deps),
               forest_depth_max=int(fd.max()), forest_depth_mean=float(fd.mean()),
               forest_levels=np.bincount(fd).tolist(),
               scc_count=len(sccs), scc_strips=int(sum(sccs)), scc_max=int(sccs[0]) if sccs else 0,
               dom_cells=F["dom_cells"], thin_runs=F["thin_runs"],
               cells_per_strip_mean=float(F["cells_per_strip"].mean()),
               cells_per_strip_p50=int(np.median(F["cells_per_strip"])),
               cells_per_strip_p90=int(np.percentile(F["cells_per_strip"], 90)),
               cells_per_strip_max=int(F["cells_per_strip"].max()),
               cell_level_max=int(F["clevel"].max()), cell_level_mean=float(F["clevel"].mean()),
               cell_levels_hist=np.bincount(np.minimum(F["clevel"], 64)).tolist(),
               cut_rounds=rounds, bands=F["bands"], bands_lit=F["bands_lit"], **N)
    if b[0] == "x1":
        c = C[b[1]]
        row["prod_bands"] = int(c["bands"]); row["prod_steps"] = int(c["steps"])
        row["prod_init"] = int(c["init_nodes"]); row["prod_strips"] = int(c["strips"])
    return row


def main():
    C = costs()
    bl = blocks()
    if len(sys.argv) == 3:
        bl = [(sys.argv[1], int(sys.argv[2]))]
    rows = []
    for b in bl:
        r = run(b, C)
        rows.append(r)
        show = {k: v for k, v in r.items() if not isinstance(v, list)}
        print(" ".join(f"{k}={v:.3f}" if isinstance(v, float) else f"{k}={v}" for k, v in show.items()), flush=True)
    if len(bl) > 1:
        (HERE / "out").mkdir(exist_ok=True)
        (HERE / "out" / "rlc_census.json").write_text(json.dumps(rows, indent=1) + "\n")
        for tag in ("x1", "dev"):
            sel = [r for r in rows if r["tag"].startswith(tag)]
            keys = [k for k, v in sel[0].items() if isinstance(v, int) and not isinstance(v, bool)]
            print("TOTAL", tag, " ".join(f"{k}={sum(r[k] for r in sel)}" for k in keys))


if __name__ == "__main__":
    main()
