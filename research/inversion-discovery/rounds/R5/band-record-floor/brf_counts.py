"""R5 band-record-floor: exact per-band counts on captured blocks (build-free, numpy).

What it counts, per block (one JSON line each):
  A. Open's sealed bands by exact replay (arena + right-end elimination + seal; copied verbatim from
     rounds/R3/forward-band-sim/fsim.py:open_bands, itself a copy of map/open-structure/verify.py, which matches
     research/cost-map/results/block-costs.tsv on 17 columns).  Checked here against block-costs bands/short/long.
  B. Store bytes a one-record-per-sealed-band emitter must write in Open's format (Band u64, inline16 slot + lens
     for non-literal bands, LONG word bytes), word-length classes and 16/32-B chunk counts.
  C. Coarsening: maximal bands P_G (constant word AND constant D->I translation; = census-tour 2.3), sealed
     boundaries inside them by class and cause (R-component boundary vs same component), tau pieces (translation
     only), R-components; rows (= visits) a consumer would have to resolve for each coarser unit; tour-consecutive
     visits crossing a sealed boundary inside one maximal band (ORACLE tour, counting only).
  D. Branch statistics of a serial band loop: class sequence (literal / inline / LONG) in seal (I) order and in
     forward-construction (D) order; in-sample Bayes error of the best h-history class predictor (a lower bound on
     class-dispatch mispredicts for ANY predictor that sees only the last h band classes of this stream).
  E. Lane statistics of a K=8 lockstep lane walk (ideal global queue in D order, counting model) for two workloads:
     P8 (a non-literal band costs w lane-steps = its word bytes, P9 convention) and P10 row-order prefix reuse
     (own lookups per band; rule of rounds/R3/post-p8-residual/prefix_reuse.py applied to the exact band list;
     ORACLE sa/isa for counting).  Per group-step terminal counts c, q = P(c >= 1), and the in-sample Bayes error of
     the 'any lane terminal' branch with h bits of its own history.

Mechanism inputs are runs + p only; sa / isa / T are analysis oracles used only for C (tour) and E (P10 reuse rule).
usage: python3 brf_counts.py ID [ID ...]    (<= 8 ids per call)
"""
from __future__ import annotations

import csv
import heapq
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

LIMIT = 16
INLINE = 16
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"
K = 8


def costs_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return r
    raise KeyError(i)


# ---------------------------------------------------------------------------------------------------
# A. exact Open replay (verbatim copy of rounds/R3/forward-band-sim/fsim.py:open_bands)
# ---------------------------------------------------------------------------------------------------
def open_bands(b):
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    pieces = []
    for s, w, c in zip(st.tolist(), ln.tolist(), by.tolist()):
        if w <= LIMIT:
            pieces.append((s, c, w, True))
        elif s <= p < s + w:
            if s < p:
                pieces.append((s, c, p - s, False))
            pieces.append((p, c, 1, True))
            if p + 1 < s + w:
                pieces.append((p + 1, c, s + w - p - 1, False))
        else:
            pieces.append((s, c, w, False))
    R = b.open_retained(LIMIT)
    m = int(R.sum())
    thin = np.bincount(L[R], minlength=256)
    thin_base = np.concatenate(([0], np.cumsum(thin)))[:256]
    strips = []
    seen = [0] * 256
    for s, c, w, k in pieces:
        if k:
            seen[c] += w
        else:
            strips.append((s, c, w, seen[c]))
    ns = len(strips)
    width = [0] + [s[2] for s in strips]
    word = [b""] + [bytes([s[1]]) for s in strips]
    top_dom, bot_dom = [], []
    x = 0
    for si, (s, c, w, tb) in enumerate(strips):
        if x < s:
            width.append(s - x); word.append(b""); g = len(width) - 1
            top_dom.append(g); bot_dom.append(g)
        top_dom.append(si + 1)
        x = s + w
    if x < n:
        width.append(n - x); word.append(b""); g = len(width) - 1
        top_dom.append(g); bot_dom.append(g)
    img = sorted(range(ns), key=lambda j: (strips[j][1], j))
    top_img, bot_img = [], []
    x = 0
    for j in img:
        s, c, w, tb = strips[j]
        rank = int(thin_base[c]) + tb
        if x < rank:
            width.append(rank - x); word.append(b""); g = len(width) - 1
            top_img.append(g); bot_img.append(g)
        bot_img.append(j + 1)
        x = rank
    if x < m:
        width.append(m - x); word.append(b""); g = len(width) - 1
        top_img.append(g); bot_img.append(g)
    top = top_img + top_dom
    bot = bot_dom + bot_img
    N = len(width)
    prv = [[0] * N, [0] * N]
    nxt = [[0] * N, [0] * N]
    for side, lst in ((0, top), (1, bot)):
        prev = 0
        for u in lst:
            nxt[side][prev] = u; prv[side][u] = prev; prev = u
        nxt[side][prev] = 0; prv[side][0] = prev

    def pop_tail(u, side):
        q = prv[side][u]; nxt[side][q] = 0; prv[side][0] = q

    def insert(at, u, side):
        nx = nxt[side][at]
        prv[side][u] = at; nxt[side][u] = nx; nxt[side][at] = u; prv[side][nx] = u

    def cut(u, side):
        a, z = prv[side][u], nxt[side][u]
        nxt[side][a] = z; prv[side][z] = a

    steps = 0
    put_bytes = 0
    left = n
    while left:
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        steps += 1
        left -= w
        if xx == yy:
            pop_tail(xx, 0); pop_tail(xx, 1)
            continue
        wx, wy = word[xx], word[yy]
        if wx and wy:
            put_bytes += len(wx) + len(wy)
        nw = wx + wy
        if aw <= bw:
            pop_tail(xx, 0); insert(yy, xx, 0); word[xx] = nw
            if aw == bw:
                cut(yy, 0); pop_tail(yy, 1)
            else:
                width[yy] = bw - w
        else:
            pop_tail(yy, 1); insert(xx, yy, 1); word[yy] = nw
            width[xx] = aw - w
    final_top = []
    u = nxt[0][0]
    while u:
        final_top.append(u); u = nxt[0][u]
    bot_start = {}
    acc = 0
    u = nxt[1][0]
    while u:
        bot_start[u] = acc; acc += width[u]; u = nxt[1][u]
    bands = []
    it = iter(final_top)
    nid = next(it); in_node = 0; k = 0
    node_of_band = []
    for a in range(256):
        end = k + int(thin[a])
        while k < end:
            wdt = min(end - k, width[nid] - in_node)
            bands.append((k, wdt, bot_start[nid] + in_node, word[nid] + bytes([a])))
            node_of_band.append(nid)
            in_node += wdt; k += wdt
            if in_node == width[nid]:
                nid = next(it, None); in_node = 0
    return dict(bands=bands, node_of_band=node_of_band, steps=steps, put_bytes=put_bytes, init_nodes=N - 1,
                final_nodes=len(final_top), strips=ns, m=m)


# ---------------------------------------------------------------------------------------------------
def bayes_err(seq, h, base):
    """in-sample minimum mispredictions of any predictor that sees the previous h symbols of seq (base-ary).
    = sum over contexts of (count - max count of the next symbol).  Optimistic (trained on the sequence itself)."""
    seq = np.asarray(seq, np.int64)
    if len(seq) <= h:
        return 0
    ctx = np.zeros(len(seq) - h, np.int64)
    for j in range(h):
        ctx = ctx * base + seq[j:len(seq) - h + j]
    nxt = seq[h:]
    key = ctx * base + nxt
    u, cnt = np.unique(key, return_counts=True)
    c_ctx = u // base
    tot = np.bincount(np.searchsorted(np.unique(c_ctx), c_ctx), weights=cnt)
    # max per context
    order = np.lexsort((-cnt, c_ctx))
    first = np.ones(len(order), bool)
    first[1:] = c_ctx[order][1:] != c_ctx[order][:-1]
    mx = cnt[order][first]
    return int(tot.sum() - mx.sum())


def transitions(seq):
    seq = np.asarray(seq)
    return int(np.count_nonzero(seq[1:] != seq[:-1]))


def lane_sim(work, k=K):
    """K-lane lockstep walk, ideal global queue: band j (in order) goes to the earliest-free lane and occupies it for
    work[j] lane-steps; it terminates at group-step start + work[j] - 1.  work[j] == 0 (a fully reused P10 band) is
    emitted in the refill of the lane that takes it (counted in the batch of group-step start - 1).
    Returns per-group-step terminal counts c[t] (index -1 = initial fill batch folded into t = 0)."""
    heap = [0] * k
    heapq.heapify(heap)
    term = []
    for s in work:
        t0 = heapq.heappop(heap)
        if s == 0:
            term.append(max(t0 - 1, 0))
            heapq.heappush(heap, t0)
        else:
            term.append(t0 + s - 1)
            heapq.heappush(heap, t0 + s)
    G = max(heap)
    c = np.bincount(np.array(term, np.int64), minlength=G)
    return c, G


def lane_stats(work, name):
    work = np.asarray(work, np.int64)
    c, G = lane_sim(work.tolist())
    busy = int(work.sum())
    any_t = (c > 0).astype(np.int64)
    out = {f"{name}_bands": int(len(work)), f"{name}_lane_steps": busy, f"{name}_group_steps": int(G),
           f"{name}_idle_lane_steps": int(G * K - busy),
           f"{name}_zero_work_bands": int((work == 0).sum()),
           f"{name}_c_hist_0_1_2_3_4plus": np.bincount(np.minimum(c, 4), minlength=5).tolist(),
           f"{name}_q_any": float(any_t.mean()) if G else 0.0,
           f"{name}_terminal_groupsteps": int(any_t.sum()),
           f"{name}_any_transitions": transitions(any_t)}
    for h in (0, 1, 2, 4, 8, 12, 16):
        out[f"{name}_any_bayes_err_h{h}"] = bayes_err(any_t, h, 2)
    return out


def run(i):
    t0 = time.time()
    b = B.load(i)
    n, L, p = b.n, b.L, b.p
    OB = open_bands(b)
    bands = OB["bands"]
    nb = len(bands)
    I0 = np.array([x[0] for x in bands], np.int64)
    H = np.array([x[1] for x in bands], np.int64)
    D0 = np.array([x[2] for x in bands], np.int64)
    words = [x[3] for x in bands]
    WL = np.array([len(w) for w in words], np.int64)
    node = np.array(OB["node_of_band"], np.int64)
    ref = costs_row(i)
    m = OB["m"]
    chk = dict(bands=(nb, int(ref["bands"])), short=(int(((WL > 1) & (WL <= INLINE)).sum()), int(ref["bands_short"])),
               long=(int((WL > INLINE).sum()), int(ref["bands_long"])), final_nodes=(OB["final_nodes"], int(ref["final_nodes"])),
               steps=(OB["steps"], int(ref["steps"])), m=(m, int(ref["m"])))
    ok = all(a == bb for a, bb in chk.values())
    cls_I = np.where(WL == 1, 0, np.where(WL <= INLINE, 1, 2))          # seal (I) order

    # ---- D order -------------------------------------------------------------------------------------
    o = np.argsort(D0, kind="stable")
    D0d, Hd, I0d, WLd = D0[o], H[o], I0[o], WL[o]
    wd = [words[j] for j in o]
    noded = node[o]
    assert D0d[0] == 0 and np.all(D0d[1:] == D0d[:-1] + Hd[:-1]) and D0d[-1] + Hd[-1] == m
    wid = {}
    Wid = np.array([wid.setdefault(w, len(wid)) for w in wd], np.int64)
    cls_D = np.where(WLd == 1, 0, np.where(WLd <= INLINE, 1, 2))
    R = b.open_retained(LIMIT)
    rows_d = np.flatnonzero(R)
    xf = rows_d[D0d]
    xl = rows_d[D0d + Hd - 1]
    cstart = R & ~np.concatenate(([False], R[:-1]))
    cid = np.cumsum(cstart) - 1
    cf, cl = cid[xf], cid[xl]
    assert np.all(cf == cl)                                   # every sealed band lies in one R-component
    ncomp = int(cstart.sum())
    Iadj = I0d[1:] == I0d[:-1] + Hd[:-1]
    Wsame = Wid[1:] == Wid[:-1]
    internal = Iadj & Wsame                                   # sealed boundary inside a maximal band
    samecomp = cf[1:] == cf[:-1]
    samenode = noded[1:] == noded[:-1]
    lit_pair = (WLd[1:] == 1) & (WLd[:-1] == 1)
    mb_id = np.concatenate(([0], np.cumsum(~internal)))      # maximal band id per sealed band (D order)
    nmb = int(mb_id[-1] + 1)
    tau_id = np.concatenate(([0], np.cumsum(~Iadj)))         # translation piece id
    ntau = int(tau_id[-1] + 1)
    # rows a consumer would resolve per coarse unit = rows in units holding >= 2 maximal bands
    def resolve_rows(unit_id):
        nmb_in = np.zeros(unit_id.max() + 1, np.int64)
        firstmb = np.ones(nb, bool); firstmb[1:] = mb_id[1:] != mb_id[:-1]
        np.add.at(nmb_in, unit_id[firstmb], 1)
        rows_in = np.bincount(unit_id, weights=Hd, minlength=len(nmb_in))
        multi = nmb_in >= 2
        hist = np.bincount(np.minimum(nmb_in, 9), minlength=10)[1:].tolist()
        return int(rows_in[multi].sum()), int(multi.sum()), hist, int((nmb_in - 1)[multi].sum())
    v_tau, u_tau, h_tau, b_tau = resolve_rows(tau_id)
    # components: a maximal band may span components, so count maximal-band PIECES per component:
    # (#sealed bands in comp) - (#internal boundaries with both sides in comp)
    sb_per_comp = np.bincount(cf, minlength=ncomp)
    int_in_comp = np.bincount(cf[1:][internal & samecomp], minlength=ncomp)
    mbp = sb_per_comp - int_in_comp
    rows_comp = np.bincount(cf, weights=Hd, minlength=ncomp)
    v_comp = int(rows_comp[mbp >= 2].sum()); u_comp = int((mbp >= 2).sum())
    h_comp = np.bincount(np.minimum(mbp, 9), minlength=10)[1:].tolist(); b_comp = int((mbp - 1)[mbp >= 2].sum())
    comp_records = int(mbp.sum())       # records if one per (component x maximal band) piece
    # rows in maximal bands that contain >= 2 sealed bands
    sb_in_mb = np.bincount(mb_id)
    rows_mb = np.bincount(mb_id, weights=Hd)
    v_mb2 = int(rows_mb[sb_in_mb >= 2].sum())
    # literal records after maximal merging
    firstmb = np.ones(nb, bool); firstmb[1:] = internal == False  # noqa: E712
    lit_mb = int(((WLd == 1) & firstmb).sum())

    # ---- tour (ORACLE): visits crossing a sealed boundary inside a maximal band ---------------------
    trows, tt, lens = b.tour(R)
    Drank = np.cumsum(R) - 1
    sb_of_D = np.repeat(np.arange(nb), Hd)
    sb_t = sb_of_D[Drank[trows]]
    mb_t = mb_id[sb_t]
    sb_n, mb_n = np.roll(sb_t, -1), np.roll(mb_t, -1)
    tour_same_sb = int((sb_t == sb_n).sum())
    tour_same_mb = int((mb_t == mb_n).sum())
    tour_cross = int(((mb_t == mb_n) & (sb_t != sb_n)).sum())
    assert np.array_equal(lens, WLd[sb_t])                    # every visit's return length = its band's word length

    # ---- B. store bytes and word classes --------------------------------------------------------------
    nl = WLd > 1
    lg = WLd > INLINE
    long_words = set(w for w in wd if len(w) > INLINE)
    out = dict(block=i, n=n, m=m, check_ok=ok, check=chk, bands=nb, literal=int((WLd == 1).sum()),
               short=int(((WLd > 1) & (WLd <= INLINE)).sum()), long=int(lg.sum()), final_nodes=OB["final_nodes"],
               strips=OB["strips"], components=ncomp, word_bytes=int(WLd.sum()), long_word_bytes=int(WLd[lg].sum()),
               distinct_long_word_bytes=int(sum(len(w) for w in long_words)), distinct_long_words=len(long_words),
               nl_wl_hist_2_16_32_64_128_256_more=np.histogram(WLd[nl], bins=[2, 17, 33, 65, 129, 257, 10**9])[0].tolist(),
               chunks32_nonliteral=int(((WLd[nl] + 31) // 32).sum()), chunks16_nonliteral=int(((WLd[nl] + 15) // 16).sum()),
               long_chunks32_beyond_first=int(((WLd[lg] + 31) // 32 - 1).sum()),
               band_width_mean=float(Hd.mean()))
    # ---- C. coarsening ---------------------------------------------------------------------------------
    out.update(maximal=nmb, internal=int(internal.sum()), internal_literal=int((internal & lit_pair).sum()),
               internal_cross_component=int((internal & ~samecomp).sum()),
               internal_same_component=int((internal & samecomp).sum()),
               internal_same_node=int((internal & samenode).sum()),
               internal_literal_cross_component=int((internal & lit_pair & ~samecomp).sum()),
               literal_records_after_merge=lit_mb,
               tau_pieces=ntau, tau_multi_mb_units=u_tau, tau_resolve_rows=v_tau, tau_mb_hist_1_9plus=h_tau,
               tau_extra_boundaries=b_tau,
               comp_multi_mb_units=u_comp, comp_resolve_rows=v_comp, comp_mb_hist_1_9plus=h_comp,
               comp_extra_boundaries=b_comp, comp_mb_pieces=comp_records,
               mb2_rows=v_mb2, tour_same_sealed=tour_same_sb, tour_same_maximal=tour_same_mb,
               tour_cross_sealed_in_maximal=tour_cross,
               bucket_splits=nb - OB["final_nodes"])
    # ---- D. branch statistics of a serial band loop ---------------------------------------------------
    for name, cl_ in (("I", cls_I), ("D", cls_D)):
        out[f"cls_{name}_transitions"] = transitions(cl_)
        out[f"cls_{name}_lit_transitions"] = transitions(cl_ == 0)
        for h in (0, 1, 2, 4, 8):
            out[f"cls_{name}_bayes_err_h{h}"] = bayes_err(cl_, h, 3)
    # serial-loop trip-count predictability: exact next word length (capped at 65) from the previous band's
    for name, wseq in (("D_nl", WLd[nl]), ("I_nl", WL[WL > 1]), ("D_all", WLd)):
        cat = np.minimum(wseq, 65)
        out[f"w_{name}_n"] = int(len(cat))
        out[f"w_{name}_same_as_prev"] = int(np.count_nonzero(cat[1:] == cat[:-1]))
        out[f"w_{name}_bayes_err_h0"] = bayes_err(cat, 0, 66)
        out[f"w_{name}_bayes_err_h1"] = bayes_err(cat, 1, 66)
    # ---- E. lane statistics -----------------------------------------------------------------------------
    work_p8 = WLd[nl]                                          # P9 convention: lookups = word bytes
    # P10 reuse (rule of prefix_reuse.py, applied to exact bands in D order = row order)
    sa = b.sa.astype(np.int64); isa = b.isa()
    st, ln, ch = b.runs()
    head = np.zeros(n + 1, bool); head[st] = True; head[p] = True
    if p + 1 < n:
        head[p + 1] = True
    HR = np.concatenate(([0], np.cumsum(head[:n].astype(np.int64))))
    g = xf[1:] - xl[:-1]
    wn = WLd[1:]
    tl = sa[xl[:-1]]
    jstar = np.zeros(nb - 1, np.int64)
    active = np.flatnonzero(wn > 1)
    s = 1
    while len(active):
        P = isa[(tl[active] + s) % n]
        hi = P + g[active]
        okk = hi < n
        cnt = np.where(okk, HR[np.minimum(hi, n - 1) + 1] - HR[P + 1], 1)
        brk = cnt > 0
        jstar[active[brk]] = s
        cont = active[~brk]
        done = cont[s >= wn[cont] - 1]
        jstar[done] = wn[done]
        active = cont[s < wn[cont] - 1]
        s += 1
    reuse = np.minimum(np.maximum(jstar - 1, 0), wn - 1)
    full = (jstar == wn) & (wn > 1)
    own = (wn - 1) - reuse + np.where(full, 0, 1)            # own lookups incl. terminal (P10 native convention)
    own_all = np.concatenate(([WLd[0]], own))
    out.update(p10_own_lookups=int(own_all.sum()), p10_reused=int(reuse.sum()), p10_full_reuse=int(full.sum()),
               p8_lookups=int(WLd.sum()), p10_own_nonliteral=int(own_all[nl].sum()))
    rnl = reuse[nl[1:]]
    out["p10_reuse_nl_hist_0_1to8_9to32_33to64_65plus"] = np.histogram(rnl, bins=[0, 1, 9, 33, 65, 10**9])[0].tolist()
    # segments = (R-component) x (F-piece of the band's first row): tasks of a forward lane walk
    psi = b.psi()
    thick = ~R
    fh = np.ones(n, bool); fh[1:] = (L[1:] != L[:-1]) | (thick[1:] & ~thick[:-1])
    fid = np.full(n, -1, np.int64); fid[thick] = np.cumsum(thick & fh)[thick] - 1
    lab = fid[psi]; F = L[psi]
    newp = np.ones(n, bool); newp[1:] = (lab[1:] != lab[:-1]) | (F[1:] != F[:-1])
    pidx = np.cumsum(newp) - 1
    seg = cf.astype(np.int64) * (int(pidx.max()) + 1) + pidx[xf]
    lit = WLd == 1
    useg_l, cnt_l = np.unique(seg[lit], return_counts=True)
    useg_n, cnt_n = np.unique(seg[nl], return_counts=True)
    assert np.array_equal(pidx[xf], pidx[xl])                # every sealed band lies inside one segment
    out["literal_iff_Rblock_piece"] = bool(np.array_equal(lab[xf] < 0, WLd == 1))
    segfirst = np.ones(nb, bool); segfirst[1:] = seg[1:] != seg[:-1]
    sf_nl = segfirst[1:][nl[1:]]
    r_nl = reuse[nl[1:]]
    out["p10_reuse_at_segment_first_nl"] = int(r_nl[sf_nl].sum())
    out["p10_reuse_interior_nl"] = int(r_nl[~sf_nl].sum())
    out["nl_segment_first_bands"] = int(sf_nl.sum() + (1 if nl[0] else 0))
    segl = np.unique(seg[nl])
    # segment-serial lane model: a lane owns a non-literal segment and walks its bands one after another
    sid_nl = np.searchsorted(segl, seg[nl])
    for name, wk in (("p8", WLd[nl]), ("p10", own_all[nl])):
        heap = [0] * K
        heapq.heapify(heap)
        term = []
        bounds = np.flatnonzero(np.diff(np.concatenate(([-1], sid_nl, [len(segl) + 1]))))
        wl_ = wk.tolist()
        for a, z in zip(bounds[:-1], bounds[1:]):
            t = heapq.heappop(heap)
            for s_ in wl_[a:z]:
                if s_ == 0:
                    term.append(max(t - 1, 0))
                else:
                    t += s_; term.append(t - 1)
            heapq.heappush(heap, t)
        G = max(heap)
        c = np.bincount(np.array(term, np.int64), minlength=G)
        out[f"{name}_seg_group_steps"] = int(G)
        out[f"{name}_seg_idle_lane_steps"] = int(G * K - int(wk.sum()))
        out[f"{name}_seg_terminal_groupsteps"] = int((c > 0).sum())
        out[f"{name}_seg_c_hist_0_1_2_3_4plus"] = np.bincount(np.minimum(c, 4), minlength=5).tolist()
        out[f"{name}_seg_any_bayes_err_h0"] = bayes_err((c > 0).astype(np.int64), 0, 2)
        out[f"{name}_seg_any_bayes_err_h8"] = bayes_err((c > 0).astype(np.int64), 8, 2)
        out[f"{name}_seg_max_segment_work"] = int(max(np.add.reduceat(wk, bounds[:-1]))) if len(wk) else 0
    out.update(literal_segments=int(len(useg_l)), literal_bands_per_segment_max=int(cnt_l.max()),
               nonliteral_segments=int(len(useg_n)),
               nl_bands_per_segment_hist_1_2_3_4_8_16plus=np.histogram(cnt_n, bins=[1, 2, 3, 4, 8, 16, 10**9])[0].tolist(),
               mixed_segments=int(len(np.intersect1d(useg_l, useg_n))))
    out.update(lane_stats(work_p8, "p8"))
    out.update(lane_stats(own_all[nl], "p10"))
    cat = np.minimum(own_all[nl], 65)
    out["p10_own_nl_same_as_prev"] = int(np.count_nonzero(cat[1:] == cat[:-1]))
    out["p10_own_nl_bayes_err_h0"] = bayes_err(cat, 0, 66)
    out["p10_own_nl_bayes_err_h1"] = bayes_err(cat, 1, 66)
    out["p10_own_nl_hist_0_1_2_4_8_16_32_more"] = np.histogram(own_all[nl], bins=[0, 1, 2, 4, 8, 16, 32, 64, 10**9])[0].tolist()
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1:]]
    assert 1 <= len(ids) <= 8
    for i in ids:
        print(json.dumps(run(i)), flush=True)
