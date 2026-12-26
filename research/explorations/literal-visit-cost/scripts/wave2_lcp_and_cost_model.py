"""Wave 2:
1. Dissect the 35.3% (x1) / 33.1% (distinct) literal visits with lcp >= 16:
   multiplicity distribution, L-run width, twin-depth (how many consecutive hops
   share a literal-band partner), and exact strip/dict blowup if collapsed.
2. Quantify exact lower bound on irreducible unique random literal visits
   (stmt_uuid + unique sha1_40 + other lcp<=7 singletons).
3. Test exactness of the monotone-band representation on captures (check that
   every maximal literal band has exact queue-rank stride +1 and exact byte F[x]).
4. Inspect sample lcp >= 64 literal visits to verify what they actually are.
5. Check non-literal vs literal working-set & traffic impact (2 MiB L3 cliff).
"""
import math
import os
import sys
from collections import Counter
from multiprocessing import Pool

import numpy as np

SCR = "/home/antigravity/.gemini/jetski/brain/d851db7150dc8b1bdf59a7a7ad9bf24f/scratch/uc"
os.environ.setdefault("UC_DATA", f"{SCR}/data")
sys.path.insert(0, f"{SCR}/tools")
import blocks as B  # noqa: E402


def one_block(args):
    sset, i = args
    b = B.load(i, sset)
    n = b.n
    L = b.L
    T = b.T
    lcp = b.lcp
    sa = b.sa
    st, ln, sym = b.runs()
    run_w = np.repeat(ln, ln)

    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows)

    # Row order arrays
    srt = np.flatnonzero(mask)
    rank = np.full(n, -1, np.int64)
    rank[srt] = np.arange(m)
    r_of = rank[rows]

    Ls = L[srt].astype(np.int64)
    o = np.argsort(Ls, kind="stable")
    qr = np.empty(m, np.int64)
    qstarts = np.searchsorted(Ls[o], np.arange(256))
    qr[o] = np.arange(m) - qstarts[Ls[o]]

    nxt_row_tour = np.roll(rows, -1)
    nxt_rank = np.empty(m, np.int64)
    nxt_rank[r_of] = rank[nxt_row_tour]
    nxt_L = np.empty(m, np.int64)
    nxt_L[r_of] = L[nxt_row_tour]
    nxt_qr = np.empty(m, np.int64)
    nxt_qr[r_of] = qr[rank[nxt_row_tour]]
    wl_r = np.empty(m, np.int64)
    wl_r[r_of] = lens
    F_r = np.empty(m, np.int64)
    F_r[r_of] = T[t]
    rw_r = run_w[srt].astype(np.int64)

    # Exact LCP max-neighbor on retained rows
    lcp_max_nbr = np.maximum(lcp, np.roll(lcp, -1))
    lcp_max_nbr[-1] = lcp[-1]
    lcp_r = lcp_max_nbr[srt]

    lit_r = wl_r == 1
    lit_lcp16 = lit_r & (lcp_r >= 16)
    lit_lcp64 = lit_r & (lcp_r >= 64)
    lit_lcp_lt8 = lit_r & (lcp_r < 8)

    # 1. Exact L-run width histogram for lit with lcp<8, lcp 8..15, lcp 16..63, lcp>=64
    def w_hist(mask_):
        w = np.minimum(rw_r[mask_], 17)
        h = np.bincount(w, minlength=18)
        return h

    wh_lt8 = w_hist(lit_r & (lcp_r < 8))
    wh_8_15 = w_hist(lit_r & (lcp_r >= 8) & (lcp_r < 16))
    wh_16_63 = w_hist(lit_r & (lcp_r >= 16) & (lcp_r < 64))
    wh_ge64 = w_hist(lit_r & (lcp_r >= 64))

    # 2. For rows with lcp_r >= 16 (and lit_r), compute EXACT forward repeat multiplicity:
    #    how many adjacent rows in F-order (full BWT!) share >= 16 bytes of forward context?
    #    (Use lcp array directly!)
    #    Wait: cluster rows into LCP>=16 intervals in FULL BWT [0, n)
    brk16 = lcp < 16
    brk16[0] = True
    cid16 = np.cumsum(brk16) - 1
    csz16 = np.bincount(cid16)
    mult16_r = csz16[cid16[srt]]  # multiplicity of >=16B forward context for each retained row!

    # Same for LCP >= 4, 8, 32, 64
    mult_hists = {}
    for thr in (4, 8, 16, 32, 64):
        brk = lcp < thr
        brk[0] = True
        cid = np.cumsum(brk) - 1
        csz = np.bincount(cid)
        mm = csz[cid[srt[lit_r]]]
        # Bins: 1, 2, 3-4, 5-8, 9-16, 17-32, 33+
        eb = [1, 2, 3, 5, 9, 17, 33, 10**9]
        h = np.array([int(((mm >= eb[j]) & (mm < eb[j + 1])).sum()) for j in range(len(eb) - 1)], dtype=np.int64)
        mult_hists[thr] = h

    # 3. For ALL literal visits, measure exact LCP=16 cluster count among literal visits:
    #    (if you collapsed every LCP>=16 literal row into its cluster, how many distinct clusters?)
    lit_cids16 = cid16[srt[lit_lcp16]]
    n_lit_clusters16 = len(np.unique(lit_cids16))
    # Also compute exact multiplicity of those clusters
    # Check: within a cluster of mult16 in 2..16, what fraction of literal rows have rw_r >= 2 vs rw_r == 1?
    m16_lit = mult16_r[lit_lcp16]
    m16_rw_lit = rw_r[lit_lcp16]
    m16_ge17 = int((m16_lit >= 17).sum())
    m16_2_16 = int(((m16_lit >= 2) & (m16_lit <= 16)).sum())
    m16_2_16_w1 = int(((m16_lit >= 2) & (m16_lit <= 16) & (m16_rw_lit == 1)).sum())
    m16_ge17_w1 = int(((m16_lit >= 17) & (m16_rw_lit == 1)).sum())

    # 4. Compute exact twin-pair depth for literal rows!
    #    Two consecutive R-ranks (r, r+1) are "twins" if wl_r[r]==wl_r[r+1]==1, F_r[r]==F_r[r+1],
    #    nxt_rank[r+1] == nxt_rank[r] + 1!
    twin = np.zeros(m, dtype=bool)
    twin[:-1] = lit_r[:-1] & lit_r[1:] & (F_r[:-1] == F_r[1:]) & (nxt_rank[1:] == nxt_rank[:-1] + 1)
    # Also check: same queue_rank+1 (exact literal band continuation!)
    # Measure exact number of steps until twin breaks (up to 64 steps)
    # Vectorized pointer doubling on twin!
    live_idx = np.flatnonzero(twin)
    nxt_pair = nxt_rank[live_idx]
    alive = np.ones(len(live_idx), dtype=bool)
    depth = np.zeros(len(live_idx), dtype=np.int32)
    cur = nxt_pair.copy()
    for step in range(1, 65):
        still = alive & (cur < m - 1) & twin[cur]
        depth[still] = step
        alive = still
        if not alive.any():
            break
        cur[alive] = nxt_rank[cur[alive]]
    # Summarize: how many literal rows have twin depth >= k for k in [1,2,4,8,16,32,64]?
    twin_r_ge = {k: int((depth >= k).sum()) for k in (0, 1, 2, 4, 8, 16, 32, 64)}

    # 5. Check exact: in F-order, for every literal row in a LCP>=64 cluster, sample 5 contexts (block 0 only)
    samples_64 = []
    if i == 0:
        idx64 = np.flatnonzero(lit_lcp64)
        step = max(1, len(idx64) // 5)
        for r_i in idx64[::step][:5]:
            bwt_row = int(srt[r_i])
            tp = int(sa[bwt_row])
            ctx = bytes(T[max(0, tp - 8) : min(n, tp + 48)])
            samples_64.append((int(lcp_r[r_i]), int(rw_r[r_i]), int(mult16_r[r_i]), bytes([int(L[bwt_row])]), ctx))

    # 6. Check exact: for EVERY literal row in R, verify queue-order monotonicity (exactness witness!)
    same_f_lit = lit_r[1:] & lit_r[:-1] & (F_r[1:] == F_r[:-1])
    # Check psi is strictly monotone in full BWT row order (always true!)
    # Check nxt_qr == prev_qr + 1 when same L and no intervening strip
    mono_ok = int((nxt_rank[1:][same_f_lit] > nxt_rank[:-1][same_f_lit]).sum())
    mono_tot = int(same_f_lit.sum())
    assert mono_ok == mono_tot, f"Monotonicity violated on block {i}!"

    # 7. Check exact: non-literal boundary visits! If a literal row r has a target that is nonlit
    #    vs a literal row whose target is lit, what is the distribution of (wlen==1, rw_r==1)
    #    and how many literal rows sit inside a maximal literal band of byte `a` with NO strip breaks?
    #    Count exact `OutQ16` chunk waste per block: sum_a ceil(thin[a] / 1008) * 2048 bytes!
    thin_by_a = np.bincount(Ls, minlength=256)
    chunks_used = int(np.sum((thin_by_a + 1007) // 1008))
    outq_alloc_kib = chunks_used * 2.0  # 2 KiB per chunk
    outq_pay_kib = m * 2.0 / 1024.0
    # Active bytes (thin[a] > 0)
    active_bytes = int((thin_by_a > 0).sum())

    # 8. Check exact distribution of `thin[a]` across top bytes (bits needed for rank within byte `a`!)
    #    Compare uniform 17/18b vs per-byte ceil(log2(thin[a]))
    per_byte_bits = sum(int(c) * max(1, (int(c) - 1).bit_length()) for c in thin_by_a if c > 0)
    # Also compute exact literal F-bucket widths (how many rows of `F` are literal per byte)
    f_lit_by_a = np.bincount(F_r[lit_r], minlength=256)
    f_lit_top17 = int(np.sort(f_lit_by_a)[::-1][:17].sum())

    # 9. Exact distinct-byte transition graph for `lit -> lit` (degree / branching factor!)
    #    For every literal row x whose target is lit, how many distinct F[x] bytes exist?
    #    How many (L[x], F[x]) edges account for 90% of literal rows?
    return dict(
        id=i, n=n, m=m, lit=int(lit_r.sum()),
        wh_lt8=wh_lt8, wh_8_15=wh_8_15, wh_16_63=wh_16_63, wh_ge64=wh_ge64,
        mult_hists=mult_hists,
        lit_lcp16=int(lit_lcp16.sum()), lit_lcp64=int(lit_lcp64.sum()), lit_lcp_lt8=int(lit_lcp_lt8.sum()),
        n_lit_clusters16=n_lit_clusters16,
        m16_ge17=m16_ge17, m16_2_16=m16_2_16, m16_2_16_w1=m16_2_16_w1, m16_ge17_w1=m16_ge17_w1,
        twin_tot=len(live_idx), twin_r_ge=twin_r_ge,
        samples_64=samples_64,
        outq_alloc_kib=outq_alloc_kib, outq_pay_kib=outq_pay_kib, active_bytes=active_bytes,
        per_byte_bits=per_byte_bits, f_lit_top17=f_lit_top17,
        mono_ok=mono_ok, mono_tot=mono_tot,
    )


def summarize(sset, ids):
    with Pool(4) as p:
        res = list(p.map(one_block, [(sset, i) for i in ids]))

    N = sum(r["n"] for r in res)
    M = sum(r["m"] for r in res)
    LIT = sum(r["lit"] for r in res)
    nb = len(res)
    print(f"============================================================")
    print(f"WAVE 2 LCP / MULTIPLICITY / TWIN / RESIDENCY: {sset} ({nb} blocks)")
    print(f"============================================================")
    print(f"n={N:,}  m={M:,}  lit={LIT:,} ({100*LIT/M:.2f}% of m)")
    print(f"Monotonicity check (psi_m strictly increasing in lit F-bucket): {sum(r['mono_ok'] for r in res):,} / {sum(r['mono_tot'] for r in res):,} EXACT")

    print("\n--- L-run width rw_r by LCP bucket (lit rows only) ---")
    for label, key in [("lcp < 8", "wh_lt8"), ("lcp 8..15", "wh_8_15"), ("lcp 16..63", "wh_16_63"), ("lcp >= 64", "wh_ge64")]:
        h = sum(r[key] for r in res)
        tot = max(1, h.sum())
        print(f"  {label:11s} ({tot:10,}, {100*tot/LIT:5.2f}% lit): w=1 {100*h[1]/tot:5.1f}% | w=2 {100*h[2]/tot:5.1f}% | w=3-4 {100*h[3:5].sum()/tot:5.1f}% | w=5-8 {100*h[5:9].sum()/tot:5.1f}% | w=9-16 {100*h[9:17].sum()/tot:5.1f}%")

    print("\n--- Forward-context multiplicity (full BWT LCP >= thr) on literal rows ---")
    mlbls = ["1", "2", "3-4", "5-8", "9-16", "17-32", "33+"]
    for thr in (4, 8, 16, 32, 64):
        h = sum(r["mult_hists"][thr] for r in res)
        print(f"  LCP>={thr:2d}: " + " | ".join(f"{mlbls[j]}:{100*h[j]/LIT:4.1f}%" for j in range(7)))

    l16 = sum(r["lit_lcp16"] for r in res)
    nc16 = sum(r["n_lit_clusters16"] for r in res)
    m16g = sum(r["m16_ge17"] for r in res)
    m16_2 = sum(r["m16_2_16"] for r in res)
    m16_2w1 = sum(r["m16_2_16_w1"] for r in res)
    m16gw1 = sum(r["m16_ge17_w1"] for r in res)
    print(f"\n--- Inside lit rows with lcp >= 16 ({l16:,} = {100*l16/LIT:.2f}% lit, {100*l16/M:.2f}% ALL m) ---")
    print(f"  Distinct LCP>=16 clusters: {nc16:,} ({nc16/nb:.1f}/blk, mean {l16/nc16:.2f} lit rows/cluster)")
    print(f"  mult 2..16 (sub-LIMIT): {m16_2:,} ({100*m16_2/l16:.1f}% of lit_lcp16)  [of which rw==1 (diff prev byte!): {m16_2w1:,}, {100*m16_2w1/max(1,m16_2):.1f}%]")
    print(f"  mult >= 17 (prev differs!): {m16g:,} ({100*m16g/l16:.1f}% of lit_lcp16)  [of which rw==1: {m16gw1:,}, {100*m16gw1/max(1,m16g):.1f}%]")

    tt = sum(r["twin_tot"] for r in res)
    print(f"\n--- Literal twin-pair closure depth (R-ranks r,r+1 both lit, same F, nxt[r+1]=nxt[r]+1) ---")
    print(f"  Base twin pairs (depth>=0): {tt:,} ({100*tt/LIT:.2f}% of lit, {100*tt/M:.2f}% of ALL m)")
    print("  Surviving depth >= k: " + " | ".join(f"k={k}:{100*sum(r['twin_r_ge'][k] for r in res)/LIT:4.1f}%" for k in (1, 2, 4, 8, 16, 32, 64)))

    print(f"\n--- OutQ16 chunk overhead & per-byte bit width ---")
    oa = sum(r["outq_alloc_kib"] for r in res) / nb
    op = sum(r["outq_pay_kib"] for r in res) / nb
    ab = sum(r["active_bytes"] for r in res) / nb
    pb = sum(r["per_byte_bits"] for r in res) / M
    t17 = sum(r["f_lit_top17"] for r in res) / LIT
    print(f"  OutQ16 alloc={oa:.1f} KiB/blk vs payload={op:.1f} KiB/blk (waste {oa-op:.1f} KiB/blk, {oa/op:.3f}x; {ab:.1f} active bytes/blk)")
    print(f"  ceil(log2(thin[a])) weighted mean = {pb:.2f} bits/visit; top-17 literal F-bytes = {100*t17:.2f}% of lit")

    print("\n--- Sample lcp >= 64 literal rows (block 0) ---")
    for lc, rw, m16, lb, ctx in res[0]["samples_64"]:
        print(f"  lcp={lc:3d} rw={rw:2d} mult16={m16:3d} L={lb!r} ctx={ctx!r}")
    print()


if __name__ == "__main__":
    for sset in ("x1", "distinct"):
        tr, _ = B.split(sset)
        summarize(sset, tr)
