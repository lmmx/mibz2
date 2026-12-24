"""identifier-core R2: link-table cache model of Open's chase vs a split (identifier-core) layout.

ANALYSIS MODEL (no decoder input is used for free; the tour order is the oracle access stream).
Access stream: one link load per visit, in Open's lane order: 96 anchors at D-ranks (root + i*m//96) mod m
(root = D(p); out_tail_tour.rs:979 as described in map/open-structure.md 1.7) cut the tour into 96
segments; 12 lanes take segments in anchor-id order (next unstarted segment to the first free lane) and
advance round-robin, one step per lane per round.
Layouts (64 B lines):
  open   : links[D(x)], 4 B entries (Open's single D-indexed table)
  split4 : K rows -> dense K table (K-rank in row order, 4 B); other rows -> dense N table (4 B)
  split3 : as split4 with 3 B K entries (18-bit next + tag + 5-bit byte)
  open3  : control, Open's D-indexed table with every entry 3 B (no class)
Cache: fully associative LRU, capacities 32 KiB (L1d), 256 KiB (L2), 1 MiB; only link loads modelled.
Price per hop (10T MLP prices, map/prices.md s4, i9p:4954-4968): L1 0.67, L2 1.33, L3 4.45 ns.
usage: cachesim.py IDS|s12|all [rule]   (rule = p1AA_id default; or lit, litAA_id)
"""
import sys, json, time
from collections import OrderedDict
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np

S12 = [47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387]
arg = sys.argv[1]
ids = S12 if arg == "s12" else (B.ids() if arg == "all" else [int(x) for x in arg.split(",")])
rule = sys.argv[2] if len(sys.argv) > 2 else "p1AA_id"
A = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF$-": A[ch] = True
CAPS = (512, 4096, 16384)
P1, P2, P3 = 0.67, 1.33, 4.45

def lru(lines, cap):
    od = OrderedDict(); hit = np.zeros(len(lines), bool)
    for i, x in enumerate(lines.tolist()):
        if x in od:
            od.move_to_end(x); hit[i] = True
        else:
            od[x] = None
            if len(od) > cap: od.popitem(last=False)
    return hit

def block(i):
    b = B.load(i); n, p = b.n, b.p
    st, ln, by = b.runs(); w = np.repeat(ln, ln)
    R = b.open_retained(); m = int(R.sum())
    D = np.cumsum(R) - 1
    psi = b.psi()
    cnt = np.bincount(b.L, minlength=256); F = np.repeat(np.arange(256, dtype=np.uint8), cnt)
    lit = R & R[psi]
    notp = np.ones(n, bool); notp[p] = False
    K = {"p1AA_id": R & (w <= 16) & A[F] & A[b.L] & notp, "lit": lit & notp,
         "litAA_id": lit & A[F] & A[b.L] & notp}[rule]
    tr, tt, tl = b.tour(R)
    dt = D[tr]                                       # D-rank of each visit, tour order
    root = int(D[p])
    anchors = (root + np.arange(96) * (m // 96)) % m
    tpos = np.empty(m, np.int64); tpos[dt] = np.arange(m)
    seg_starts = tpos[anchors]                       # tour positions of anchors, in anchor-id order
    order = np.argsort(seg_starts, kind="stable")
    # segments are cut at anchors in tour order; segment sid starts at anchor sid
    starts_sorted = seg_starts[order]
    seg_len_sorted = np.diff(np.append(starts_sorted, m))
    seg_len = np.empty(96, np.int64); seg_len[order] = seg_len_sorted
    # lane schedule (anchor-id order), generic lengths
    nl = 12; lane_t = np.zeros(nl, np.int64)
    pos_lane = np.empty(m, np.int64); pos_k = np.empty(m, np.int64)
    for sid in range(96):
        l = int(np.argmin(lane_t)); a, L_ = int(seg_starts[sid]), int(seg_len[sid])
        pos_lane[a:a + L_] = l; pos_k[a:a + L_] = lane_t[l] + np.arange(L_); lane_t[l] += L_
    g = np.lexsort((pos_lane, pos_k))                # global access order -> tour positions
    rows = tr[g]; isK = K[rows]
    Kr = np.cumsum(K) - 1; Nmask = R & ~K; Nr = np.cumsum(Nmask) - 1
    nK = int(K.sum())
    layouts = {
        "open": D[rows] >> 4,
        "split4": np.where(isK, Kr[rows] >> 4, (1 << 40) + (Nr[rows] >> 4)),
        "split3": np.where(isK, (Kr[rows] * 3) >> 6, (1 << 40) + (Nr[rows] >> 4)),
        "open3": (D[rows] * 3) >> 6,            # control: every link 3 B, no class (narrow links, DE:277/186)
    }
    res = dict(id=i, m=m, K=nK, lanes_makespan=int(lane_t.max()), rule=rule)
    for name, lines in layouts.items():
        hits = [lru(lines, c) for c in CAPS]
        for cls, sel in (("K", isK), ("N", ~isK)):
            h1, h2, h3 = (int(h[sel].sum()) for h in hits)
            res[f"{name}_{cls}"] = dict(v=int(sel.sum()), h32k=h1, h256k=h2, h1m=h3)
    return res

t0 = time.time()
out = []
for i in ids:
    r = block(i); out.append(r)
    print(json.dumps(r), flush=True)
print(f"# {len(ids)} blocks {time.time() - t0:.1f} s", file=sys.stderr)
