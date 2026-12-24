"""Route I obligations (ANALYSIS ONLY; oracles sa, lcp, T):
 (a) navigation tour over R = H u Tails (all run boundaries + p): visits, components, pieces of the first-return
     map (R1 tourstats.stats: P_unl unlabelled pieces = navigation bands, P_adj), priced as R1 nav_floor:
     V x (chase .9326 + wire .2151) + P_unl x seal 5.9209 (i9-floors.json headroom floors, as R1);
 (b) the lambda min-plus system  l(k) = d(k) + min_{(pc(k1), k1]} lcp  (L3): dependency depth (Jacobi rounds
     needed) where a head depends on the argmin row of its range (a head, or the stretch head of an interior
     row), and how many heads the ranges of the attractor's next-heads cover.
usage: python3 routeI.py ID ..."""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R2/lex-phrase-starts")
import blocks as B  # noqa: E402
import tourstats as TS  # noqa: E402
from census import lex_parse, sparse_min  # noqa: E402


def rmq_arg(a, lo, hi, lv):
    """argmin of a over [lo, hi] (inclusive), leftmost-free: any argmin; vectorised via sparse table of values"""
    ln = hi - lo + 1
    j = np.floor(np.log2(ln)).astype(np.int64)
    out = np.empty(len(lo), np.int64)
    for jj in np.unique(j):
        m = j == jj
        t = lv[jj]
        out[m] = np.minimum(t[lo[m]], t[hi[m] - (1 << jj) + 1])
    return out


for bid in map(int, sys.argv[1:]):
    t0 = time.time()
    b = B.load(bid)
    n, p = b.n, b.p
    sa = b.sa.astype(np.int64)
    lcp = b.lcp.astype(np.int64)
    isa = b.isa()
    st, ln, by = b.runs()
    r = len(st)
    head = np.zeros(n, bool)
    head[st] = True
    tails = st + ln - 1
    rec = dict(id=bid, n=n, r=r)
    # (a) tour statistics of R = H (+p) and R = H u Tails (+p): R1 tourstats; nav floor as R1 price_families.py
    H = TS.Hasher(b.T)
    for name, sets in (("H", (st,)), ("HT", (st, tails))):
        mask = np.zeros(n, bool)
        for a in sets:
            mask[a] = True
        mask[p] = True
        s = TS.stats(b, mask, H)
        d = {k: int(s[k]) for k in ("V", "k", "P_unl", "P_rl_unl", "P_rl_adj")}
        d["nav_floor_ms"] = (s["V"] * (0.9326 + 0.2151) + s["P_rl_unl"] * 5.9209) / 1e6
        d["nav_bookkeep_ms"] = d["nav_floor_ms"] + s["V"] * 0.2151 / 1e6
        rec[name] = d
    # (b) lambda dependency structure
    hpos = np.sort(sa[st])
    dlen = np.diff(np.append(hpos, hpos[0] + n))
    krow = isa[hpos]                                   # heads in text order
    k1 = np.roll(krow, -1)
    run_of_row = np.repeat(np.arange(r), ln)
    o = np.lexsort((st, by))
    prev_tail = np.full(r, -1, np.int64)
    same = by[o][1:] == by[o][:-1]
    prev_tail[o[1:][same]] = (st[o[:-1]] + ln[o[:-1]] - 1)[same]
    pc = prev_tail[run_of_row[k1]]
    has = pc >= 0
    # argmin row of lcp over (pc, k1]: encode (lcp << 20 | row) so min gives a deterministic argmin
    key = (lcp << 21) | np.arange(n, dtype=np.int64)
    lv = sparse_min(key) if False else None
    lvk = [key]
    kk = 1
    while 2 * kk <= n:
        lvk.append(np.minimum(lvk[-1][:-kk], lvk[-1][kk:]))
        kk *= 2
    am = rmq_arg(key, pc[has] + 1, k1[has], lvk) & ((1 << 21) - 1)
    del lvk
    # dependency of head (text index i): on the head whose stretch contains row am (head itself, or stretch head)
    pos_am = sa[am]
    sidx = np.searchsorted(hpos, pos_am, side="right") - 1
    sidx = np.where(sidx >= 0, sidx, len(hpos) - 1)
    dep = np.full(len(hpos), -1, np.int64)
    idx_has = np.flatnonzero(has)
    dep[idx_has] = sidx
    rec["lam_at_head"] = int(head[am].sum())
    rec["lam_interior"] = int((~head[am]).sum())
    # dependency (L3 + L1): stretch i's values are fixed by its END value 1 + lam(k1); lam(k1) = lcp[am], and
    # lcp[am] = end value of the stretch g containing am plus (d(g) - 1 - offset), so stretch i depends on
    # stretch g = dep[i] with lam_end(g) < lam_end(i) (well-founded); roots: next head first of its byte
    lam_end = np.full(len(hpos), -1, np.int64)
    lam_end[idx_has] = lcp[am]
    okd = dep >= 0
    rec["dep_edges"] = int(okd.sum())
    gl = dep[okd]
    rec["dep_strict_decrease"] = int(((lam_end[gl] < lam_end[okd]) | (lam_end[gl] < 0)).sum())
    dep2 = np.where(okd, dep, -1)
    dep2[okd] = np.where(lam_end[dep[okd]] >= 0, dep[okd], -1)   # dependency on a root ends the chain
    cur = np.arange(len(hpos))
    depth = np.zeros(len(hpos), np.int64)
    act = dep2[cur] >= 0
    rounds = 0
    while act.any() and rounds < 50000:
        rounds += 1
        depth[act] += 1
        cur[act] = dep2[cur[act]]
        act[act] = dep2[cur[act]] >= 0
    rec["dep_rounds_cap_hit"] = bool(act.any())
    rec["lam_dep_depth_max"] = int(depth.max())
    rec["lam_dep_depth_mean"] = float(depth.mean())
    rec["lam_dep_depth_p50_p90_p99"] = [int(x) for x in np.percentile(depth, [50, 90, 99])]
    # coverage: heads lying in the (pc, k1] ranges of the attractor's next-heads
    PL = lcp[isa]
    S = lex_parse(PL, n)
    sidxS = np.searchsorted(hpos, S, side="right") - 1
    sidxS = np.where(sidxS >= 0, sidxS, len(hpos) - 1)
    need = np.unique(sidxS)                       # attractor stretches (text index of their head)
    nh = need[has[need]]
    lo = pc[nh] + 1
    hi = k1[nh]
    cov = np.zeros(n + 1, np.int64)
    np.add.at(cov, lo, 1)
    np.add.at(cov, hi + 1, -1)
    covered = np.cumsum(cov)[:n] > 0
    rec["heads_covered_by_needed_ranges"] = int((covered & head).sum())
    # start anatomy: head starts' phrase lengths; non-head starts' distance to the nearest head position
    ell = np.minimum(PL[S], n - S)
    ell = np.where(ell > 0, ell, 1)
    hs = head[isa[S]]
    rec["sum_len_head_starts"] = int(ell[hs].sum())
    off = S - hpos[sidxS]
    off = np.where(off >= 0, off, off + n)
    dS = dlen[sidxS]
    nh_ = ~hs
    rec["nonhead_starts"] = int(nh_.sum())
    rec["sum_off_nonhead"] = int(off[nh_].sum())
    rec["sum_min_off_nonhead"] = int(np.minimum(off[nh_], dS[nh_] - off[nh_]).sum())
    # lambda dependency closure from the needed (attractor) stretches along dep (exact values needed)
    inC = np.zeros(len(hpos), bool)
    inC[need] = True
    frontier = need
    while len(frontier):
        nx = dep2[frontier]
        nx = nx[nx >= 0]
        nx = nx[~inC[nx]]
        nx = np.unique(nx)
        inC[nx] = True
        frontier = nx
    rec["needed_stretches"] = int(len(need))
    rec["lam_closure"] = int(inC.sum())
    # minimal psi/LF moves to reach every non-head start from known positions (heads, tails, position 0):
    # per gap (a, b) between consecutive known positions holding non-head starts s1 < .. < sm:
    # cost = (b - a) - max consecutive difference in {a, s1..sm, b}
    for nm, kn in (("H", sa[st]), ("HT", np.concatenate([sa[st], sa[tails]]))):
        known = np.unique(np.append(kn, 0))
        q = np.sort(S[~hs])
        q = q[~np.isin(q, known)]
        gi = np.searchsorted(known, q, side="right") - 1          # gap index (known[gi] < q)
        a = known[gi]
        bnext = np.where(gi + 1 < len(known), known[np.minimum(gi + 1, len(known) - 1)], known[0] + n)
        # consecutive differences inside each gap: first point - a, between points, b - last point
        newgap = np.ones(len(q), bool)
        newgap[1:] = gi[1:] != gi[:-1]
        lastin = np.ones(len(q), bool)
        lastin[:-1] = gi[:-1] != gi[1:]
        diff_prev = np.where(newgap, q - a, q - np.roll(q, 1))
        tail_diff = (bnext - q)[lastin]
        # max over each gap of {diff_prev of its points, tail_diff}
        gid = np.cumsum(newgap) - 1
        mx = np.zeros(gid[-1] + 1 if len(q) else 0, np.int64)
        np.maximum.at(mx, gid, diff_prev)
        mx = np.maximum(mx, tail_diff)
        span = (bnext - a)[lastin]
        rec[f"moves_nonhead_{nm}"] = int((span - mx).sum())
        rec[f"gaps_with_nonhead_{nm}"] = int(len(mx))
    rec["secs"] = round(time.time() - t0, 1)
    print(json.dumps(rec), flush=True)
