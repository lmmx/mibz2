"""Independent check of R5 band-record-floor (build-free, numpy).  Does NOT import the inventor's brf_*.py.

Per block (one JSON line):
  0. Open oracle: sealed bands from the shared Open replay (R3 forward-band-sim fsim.open_bands, itself a copy of
     map/open-structure/verify.py), validated here against block-costs.tsv (bands, short, long, final_nodes, steps, m).
  1. Independent band law from (L, p) only: two row-adjacent retained rows z, z+1 are in one band iff their forward
     paths co-travel (psi^j(z+1) = psi^j(z) + 1 and equal F bytes at every step) and both return to R at the same step.
     Bands = connected runs.  Compared with Open's sealed bands (D-starts, widths, I-starts, word lengths).
  2. Maximal bands by the census-tour definition (D-consecutive, equal forward word W, G(a+1) = G(a) + 1), words by
     ORACLE (sa, lcp; counting only).  Internal sealed boundaries, their classes, cross-component share.
  3. Segments = R-component x F-piece of the first step (F-piece = maximal F-run with constant (fragment of psi(y),
     F byte)).  Literal law (literal segment == one literal band), bands inside one segment, mixed segments.
  4. K-lane lockstep schedules for the batched emitter (P8 workload: a non-literal band costs w lane-steps):
     (a) ideal global queue of bands in D order, (b) segment-serial (a lane owns a non-literal segment), and
     (c) segment-serial with seeds every X rows (R4 left-margin seeding: the lane starting at a seed first walks the
     straddling band, without emitting it).  Terminal counts per group-step c, q, Bayes error of the any-terminal
     branch (h0, h8), loop-exit events (c >= 2, c >= 3), group-steps.
  5. Tour (ORACLE): consecutive visits in one sealed / one maximal band.
usage: python3 chk_brf.py ID [ID ...]  (<= 8)
"""
from __future__ import annotations

import csv
import heapq
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
import blocks as B  # noqa: E402
import fsim  # noqa: E402  (shared Open replay only: fsim.open_bands)

LIMIT, INLINE, K = 16, 16, 8
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"


def costs_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return r
    raise KeyError(i)


def bayes(seq, h):
    """in-sample min mispredicts of any predictor seeing the previous h bits (binary sequence)."""
    s = np.asarray(seq, np.int64)
    if len(s) <= h:
        return 0
    ctx = np.zeros(len(s) - h, np.int64)
    for j in range(h):
        ctx = ctx * 2 + s[j:len(s) - h + j]
    nx = s[h:]
    ones = np.bincount(ctx, weights=nx, minlength=1 << h) if h else np.array([nx.sum()])
    tot = np.bincount(ctx, minlength=1 << h) if h else np.array([len(nx)])
    return int(np.minimum(ones, tot - ones).sum())


def forward_returns(R, psi):
    """for every retained row z: return length l(z) >= 1 and terminal row psi^l(z) (first return to R)."""
    z = np.flatnonzero(R)
    y = psi[z]
    l = np.ones(len(z), np.int64)
    term = np.full(len(z), -1, np.int64)
    act = np.arange(len(z))
    while len(act):
        inr = R[y]
        term[act[inr]] = y[inr]
        keep = ~inr
        act, y = act[keep], psi[y[keep]]
        l[act] += 1
    return z, l, term


def cotravel_pairs(R, psi, F, za):
    """za: retained rows z with z+1 retained.  True iff z, z+1 are in one band by the forward law."""
    ya, yb = za.copy(), za + 1
    res = np.zeros(len(za), bool)
    act = np.arange(len(za))
    while len(act):
        ok = F[ya] == F[yb]
        act, ya, yb = act[ok], ya[ok], yb[ok]
        ya, yb = psi[ya], psi[yb]
        ra, rb = R[ya], R[yb]
        both = ra & rb
        res[act[both]] = True                      # q-ranks consecutive checked by caller
        cont = ~ra & ~rb & (yb == ya + 1)
        act, ya, yb = act[cont], ya[cont], yb[cont]
    return res


def schedule(tasks, k=K):
    """tasks: list of lists of works (each inner list runs serially on one lane; a work w > 0 occupies w lane-steps,
    its band terminates at the last of them; a negative work -w is a non-emitting walk (seed straddle)).
    Returns per-group-step terminal counts and busy lane-steps."""
    heap = [0] * k
    heapq.heapify(heap)
    term = []
    busy = 0
    for tl in tasks:
        t = heapq.heappop(heap)
        for w in tl:
            t += abs(w); busy += abs(w)
            term.append(t - 1)          # a straddle walk's end is a terminal event too (refill, no record)
        heapq.heappush(heap, t)
    G = max(heap)
    c = np.bincount(np.array(term, np.int64), minlength=G)
    return c, G, busy


def sched_stats(c, G, busy, useful, nl, name):
    any_t = (c > 0).astype(np.int64)
    return {f"{name}_G": int(G), f"{name}_busy": int(busy), f"{name}_waste": round(busy / useful - 1, 4) if useful else 0,
            f"{name}_idle_frac": round(1 - busy / (G * K), 4) if G else 0,
            f"{name}_tgs": int(any_t.sum()), f"{name}_c_hist_0_1_2_3_4p": np.bincount(np.minimum(c, 4), minlength=5).tolist(),
            f"{name}_bayes_h0": bayes(any_t, 0), f"{name}_bayes_h8": bayes(any_t, 8), f"{name}_bayes_h16": bayes(any_t, 16),
            f"{name}_ge2": int((c >= 2).sum()), f"{name}_ge3": int((c >= 3).sum()), f"{name}_terminals": int(c.sum())}


def run(i):
    t0 = time.time()
    b = B.load(i)
    n, p, L = b.n, b.p, b.L
    R = b.open_retained(LIMIT)
    m = int(R.sum())
    psi = b.psi()
    F = L[psi]
    # q-rank of retained rows: order by (L byte, row) = Open's per-byte thin queues
    zr = np.flatnonzero(R)
    q = np.full(n, -1, np.int64)
    q[zr[np.lexsort((zr, L[zr]))]] = np.arange(m)
    Drank = np.full(n, -1, np.int64)
    Drank[zr] = np.arange(m)

    # ---- 0. Open oracle --------------------------------------------------------------------------------
    OB = fsim.open_bands(b)
    ob = OB["bands"]
    I0 = np.array([x[0] for x in ob], np.int64)
    H = np.array([x[1] for x in ob], np.int64)
    D0 = np.array([x[2] for x in ob], np.int64)
    WL = np.array([len(x[3]) for x in ob], np.int64)
    ref = costs_row(i)
    chk = dict(bands=(len(ob), int(ref["bands"])), short=(int(((WL > 1) & (WL <= INLINE)).sum()), int(ref["bands_short"])),
               long=(int((WL > INLINE).sum()), int(ref["bands_long"])), final_nodes=(OB["final_nodes"], int(ref["final_nodes"])),
               steps=(OB["steps"], int(ref["steps"])), m=(OB["m"], int(ref["m"])))
    open_ok = all(a == c for a, c in chk.values())
    o = np.argsort(D0, kind="stable")
    I0, H, D0, WL = I0[o], H[o], D0[o], WL[o]
    words = [ob[j][3] for j in o]
    nb = len(D0)

    # ---- 1. independent forward band law --------------------------------------------------------------
    z, l, term = forward_returns(R, psi)                    # z == zr (row order == D order)
    G = q[term]                                             # successor q-rank
    adj = np.flatnonzero(R[:-1] & R[1:])                    # row-adjacent retained pairs (z, z+1)
    same = np.zeros(m - 1, bool)                            # same band between D-ranks a, a+1
    ct = cotravel_pairs(R, psi, F, adj)
    a_idx = Drank[adj]
    same[a_idx] = ct & (l[a_idx] == l[a_idx + 1]) & (G[a_idx + 1] == G[a_idx] + 1)
    my_starts = np.concatenate(([0], np.flatnonzero(~same) + 1))
    my_w = np.diff(np.append(my_starts, m))
    law_eq_open = bool(len(my_starts) == nb and np.array_equal(my_starts, D0) and np.array_equal(my_w, H)
                       and np.array_equal(G[D0], I0) and np.array_equal(l[D0], WL))
    # word content of every band (first and last row) from the forward walk vs Open's word: oracle T
    sa = b.sa.astype(np.int64)
    T = b.T
    Tt = np.concatenate((T, T[: int(WL.max()) + 1]))
    wfirst_ok = all(Tt[sa[zr[d]]: sa[zr[d]] + w].tobytes() == wd for d, w, wd in zip(D0.tolist(), WL.tolist(), words))
    last = D0 + H - 1
    wlast_ok = all(Tt[sa[zr[d]]: sa[zr[d]] + w].tobytes() == wd for d, w, wd in zip(last.tolist(), WL.tolist(), words))

    # ---- 2. maximal bands (census definition, oracle words) ------------------------------------------
    lcp = b.lcp.astype(np.int64)
    # LCP of rotations at D-adjacent retained rows z_a < z_{a+1}: min lcp over (z_a, z_{a+1}]
    lo, hi = zr[:-1] + 1, zr[1:] + 1
    lcp_pair = np.minimum.reduceat(lcp, lo)[: m - 1] if m > 1 else np.zeros(0, np.int64)
    # reduceat over [lo_k, lo_{k+1}) = [z_a+1, z_{a+1}+1) since lo_{k+1} = z_{a+1}+1 = hi_k
    assert np.array_equal(lo[1:], hi[:-1])
    lcp_pair[-1] = lcp[lo[-1]: hi[-1]].min()
    Weq = (l[:-1] == l[1:]) & (lcp_pair >= l[:-1])
    Gc = G[1:] == G[:-1] + 1
    mx_same = Weq & Gc
    # every sealed band inside one maximal band, and every sealed-internal pair is maximal-internal
    sealed_internal = np.ones(m - 1, bool)
    sealed_internal[D0[1:] - 1] = False
    inside_ok = bool(np.all(mx_same[sealed_internal]))
    bnd = D0[1:] - 1                                        # D-rank a of each sealed boundary (a, a+1)
    internal = mx_same[bnd]                                 # sealed boundary inside a maximal band
    comp_start = R & ~np.concatenate(([False], R[:-1]))
    cid = np.cumsum(comp_start) - 1
    cidD = cid[zr]
    crosscomp = cidD[bnd + 1] != cidD[bnd]
    litb = WL == 1
    lit_pair = litb[1:] & litb[:-1]
    n_max = nb - int(internal.sum())
    # translation pieces (G consecutive only) and the rows a consumer would resolve
    tau_break = ~Gc[bnd]
    n_tau = 1 + int(tau_break.sum())
    sb_mb = np.concatenate(([0], np.cumsum(~internal)))     # maximal-band id per sealed band
    sb_tau = np.concatenate(([0], np.cumsum(tau_break)))
    first_mb = np.ones(nb, bool); first_mb[1:] = ~internal
    mb_per_tau = np.bincount(sb_tau, weights=first_mb.astype(float))
    rows_tau = np.bincount(sb_tau, weights=H)
    tau_resolve_rows = int(rows_tau[mb_per_tau >= 2].sum())
    ncomp = int(comp_start.sum())
    bcomp = cidD[D0]
    assert np.array_equal(bcomp, cidD[last])                # every sealed band in one R-component
    mbp = np.bincount(bcomp, weights=first_mb.astype(float), minlength=ncomp)
    # a maximal band continuing from the previous component starts no new piece in this component: add those
    cont_into = np.zeros(ncomp)
    np.add.at(cont_into, bcomp[1:][internal & crosscomp], 1)
    mbp = mbp + cont_into
    rows_comp = np.bincount(bcomp, weights=H, minlength=ncomp)
    comp_resolve_rows = int(rows_comp[mbp >= 2].sum())

    # ---- 3. segments and the literal law ---------------------------------------------------------------
    thick = ~R
    fh = np.ones(n, bool)
    fh[1:] = (L[1:] != L[:-1]) | (thick[1:] & ~thick[:-1])
    fid = np.full(n, -1, np.int64)
    fid[thick] = np.cumsum(thick & fh)[thick] - 1
    lab = fid[psi]
    newp = np.ones(n, bool)
    newp[1:] = (lab[1:] != lab[:-1]) | (F[1:] != F[:-1])
    pidx = np.cumsum(newp) - 1
    xf, xl = zr[D0], zr[last]
    band_in_one_seg = bool(np.array_equal(pidx[xf], pidx[xl]))
    seg_key = bcomp * (int(pidx.max()) + 1) + pidx[xf]
    segfirst = np.ones(nb, bool); segfirst[1:] = seg_key[1:] != seg_key[:-1]
    sid = np.cumsum(segfirst) - 1
    nseg = int(sid[-1] + 1)
    seg_lit = np.zeros(nseg, bool); seg_lit[sid] = lab[xf] < 0
    bands_per_seg = np.bincount(sid)
    literal_law = bool(np.array_equal(lab[xf] < 0, litb) and np.all(bands_per_seg[seg_lit] == 1))
    mixed = int(len(np.intersect1d(np.unique(sid[litb]), np.unique(sid[~litb]))))
    # segment must also be a whole segment: literal band == the full (component x piece) intersection
    # (start is segment start; end is min(component end, piece end))
    seg_rows_ok = True
    if litb.any():
        cend = np.flatnonzero(np.diff(np.concatenate((R.astype(np.int8), [0]))) == -1) + 1   # component ends (rows)
        ce = cend[np.searchsorted(cend, xf, side="right")]
        pend = np.flatnonzero(np.append(newp[1:], True)) + 1                                  # piece ends
        pe = pend[pidx[xf]]
        segend = np.minimum(ce, pe)
        seg_rows_ok = bool(np.all((xl + 1)[litb] == segend[litb]))
    nl = ~litb

    # ---- 4. lane schedules (P8 workload) --------------------------------------------------------------
    out = {}
    wnl = WL[nl]
    useful = int(wnl.sum())
    c, Gs, busy = schedule([[int(w)] for w in wnl])
    out.update(sched_stats(c, Gs, busy, useful, int(nl.sum()), "ideal"))
    nls = sid[nl]
    bounds = np.flatnonzero(np.diff(np.concatenate(([-1], nls, [nls.max() + 1 if len(nls) else 0]))))
    seg_tasks = [wnl[a:z_].tolist() for a, z_ in zip(bounds[:-1], bounds[1:])]
    c, Gs, busy = schedule(seg_tasks)
    out.update(sched_stats(c, Gs, busy, useful, int(nl.sum()), "seg"))
    # seeded: cut segments at seed rows every X rows (row coordinate); the piece starting at a seed first walks
    # the band straddling the seed (non-emitting, w lane-steps) unless the seed is a band start.
    for X in (64, 256):
        tasks = []
        rows0 = xf[nl]
        for a, z_ in zip(bounds[:-1], bounds[1:]):
            ws = wnl[a:z_]
            r0 = rows0[a:z_]
            r1 = r0 + H[nl][a:z_]                           # band end (exclusive)
            seedrow = (r0 // X)                              # seed interval of each band start
            cur, curseed = [], seedrow[0]
            for k_ in range(len(ws)):
                if seedrow[k_] != curseed:
                    tasks.append(cur)
                    # straddle walk: the band containing the seed row (seedrow*X) unless it starts there
                    cur = [] if r0[k_] == seedrow[k_] * X else [-int(ws[k_ - 1])]
                    curseed = seedrow[k_]
                cur.append(int(ws[k_]))
            tasks.append(cur)
        c, Gs, busy = schedule(tasks)
        out.update(sched_stats(c, Gs, busy, useful, int(nl.sum()), f"seedX{X}"))

    # ---- 5. tour (ORACLE) ------------------------------------------------------------------------------
    trows, tt, lens = b.tour(R)
    sb_of_D = np.repeat(np.arange(nb), H)
    sb_t = sb_of_D[Drank[trows]]
    mb_t = sb_mb[sb_t]
    sbn, mbn = np.roll(sb_t, -1), np.roll(mb_t, -1)
    tour_len_ok = bool(np.array_equal(lens, WL[sb_t]))

    res = dict(block=i, n=n, m=m, p=p, p_retained_alone=bool(not R[p - 1] and not R[(p + 1) % n]) if 0 < p < n - 1 else None,
               open_ok=open_ok, check=chk, law_eq_open=law_eq_open, word_first_ok=wfirst_ok, word_last_ok=wlast_ok,
               bands=nb, literal=int(litb.sum()), short=int(((WL > 1) & (WL <= INLINE)).sum()), long=int((WL > INLINE).sum()),
               word_bytes=int(WL.sum()), nl_word_bytes=useful,
               maximal=n_max, internal=int(internal.sum()), internal_literal=int((internal & lit_pair).sum()),
               internal_cross_comp=int((internal & crosscomp).sum()), internal_same_comp=int((internal & ~crosscomp).sum()),
               inside_ok=inside_ok, tau=n_tau, tau_resolve_rows=tau_resolve_rows, components=ncomp,
               comp_pieces=int(mbp.sum()), comp_resolve_rows=comp_resolve_rows,
               segments=nseg, literal_segments=int(seg_lit.sum()), nonliteral_segments=int((~seg_lit).sum()),
               band_in_one_seg=band_in_one_seg, literal_law=literal_law, literal_is_whole_segment=seg_rows_ok, mixed=mixed,
               nl_bands_per_seg_hist_1_2_3_4to7_8to15_16p=np.histogram(bands_per_seg[~seg_lit], bins=[1, 2, 3, 4, 8, 16, 10**9])[0].tolist(),
               tour_same_sealed=int((sb_t == sbn).sum()), tour_same_maximal=int((mb_t == mbn).sum()),
               tour_cross_sealed_in_maximal=int(((mb_t == mbn) & (sb_t != sbn)).sum()), tour_len_ok=tour_len_ok,
               nl_codes_no_dedup=int(nl.sum()) + 256, bits=int(np.ceil(np.log2(max(m, 2)))))
    res.update(out)
    res["secs"] = round(time.time() - t0, 1)
    return res


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1:]]
    assert 1 <= len(ids) <= 8
    for i in ids:
        print(json.dumps(run(i)), flush=True)
