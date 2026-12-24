"""R6 mtf-window, step 1 (ANALYSIS ONLY; build-free).

For each block: exact bzip2 MTF ranks of the maximal L runs (initial list = in-use bytes ascending, as
src/runs.rs:415 + seq_to_unseq), Open's retained set R (LIMIT 16 + primary), and for every downstream decision the
record distance to the content it depends on:

  W0  window-0 decisions Pass 1 already makes: f_s = C[c] + occ_c(pos) == lf[pos]; tb / I-rank by per-byte counters
  LIT literal(x) for x in R  (psi(x) in R): run distance and same-byte run distance of psi(x) from x's run
  PIDX strip image's row-tiling piece (the L run containing f_s): run distance
  PATH every retained row's whole forward path to its return (Psi_R): max run distance over the path
  BAND Open's sealed bands (exact replay of map/open-structure/verify.py's arena + right-end elimination + seal) and
       maximal bands (constant translation D->I and word): fraction of bands whose rows' whole paths and boundary
       rows' first steps lie within W runs
  MTF  check of the MTF law: rank(k) = #distinct bytes among runs strictly between the previous same-byte run and k

sa / T / lcp / isa are used ONLY as analysis oracles (tour order, word equality); lf/psi are the decoder's LF
(C[c] + rank_c, per-run constants of Pass 1). Writes one JSON line per block and an npz of per-run arrays for
mw_window.py.

usage: python3 mw_counts.py OUTDIR id [id ...]
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B  # noqa: E402

LIMIT = 16
WS = [0, 1, 2, 4, 8, 16, 32, 64, 128, 256, 1024, 4096, 16384]


def mtf_run_ranks(by):
    """bzip2 MTF rank of each maximal run's first byte (later bytes of a run have rank 0 = RUNA/RUNB)."""
    lst = sorted(set(by.tolist()))
    out = np.empty(len(by), np.int32)
    for k, c in enumerate(by.tolist()):
        i = lst.index(c)
        out[k] = i
        if i:
            del lst[i]
            lst.insert(0, c)
    return out


def mtf_law_check(by, rk):
    """rank(k) == #{b : last[b] > last[c]} with last = index of each byte's latest run before k (seen bytes)."""
    last = {}
    bad = 0
    checked = 0
    for k, c in enumerate(by.tolist()):
        if c in last:
            lc = last[c]
            r = sum(1 for v in last.values() if v > lc)
            checked += 1
            bad += int(r != rk[k])
        last[c] = k
    return checked, bad


def frac_le(d, ws=WS):
    d = np.abs(np.asarray(d))
    if len(d) == 0:
        return {}
    return {str(w): round(float(np.count_nonzero(d <= w)) / len(d), 6) for w in ws}


def quant(d):
    d = np.abs(np.asarray(d))
    if len(d) == 0:
        return {}
    q = np.quantile(d, [0.1, 0.25, 0.5, 0.75, 0.9])
    return dict(p10=float(q[0]), p25=float(q[1]), med=float(q[2]), p75=float(q[3]), p90=float(q[4]),
                mean=float(d.mean()))


def open_replay(b, R):
    """Exact mirror of map/open-structure/verify.py run(): arena, right-end elimination, seal.
    Returns bands (k0, wdt, dst, node, byte), node word lengths, steps, and per-node extension counts."""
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
    wlen = [0] + [1 for _ in strips]
    top_dom, bot_dom = [], []
    x = 0
    for si, (s, c, w, tb) in enumerate(strips):
        if x < s:
            width.append(s - x); wlen.append(0); g = len(width) - 1
            top_dom.append(g); bot_dom.append(g)
        top_dom.append(si + 1)
        x = s + w
    if x < n:
        width.append(n - x); wlen.append(0); g = len(width) - 1
        top_dom.append(g); bot_dom.append(g)
    img = sorted(range(ns), key=lambda j: (strips[j][1], j))
    top_img, bot_img = [], []
    x = 0
    for j in img:
        s, c, w, tb = strips[j]
        rank = int(thin_base[c]) + tb
        if x < rank:
            width.append(rank - x); wlen.append(0); g = len(width) - 1
            top_img.append(g); bot_img.append(g)
        bot_img.append(j + 1)
        x = rank
    if x < m:
        width.append(m - x); wlen.append(0); g = len(width) - 1
        top_img.append(g); bot_img.append(g)
    top = top_img + top_dom
    bot = bot_dom + bot_img
    N = len(width)
    ext = [0] * N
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
    steps_ee = 0
    steps_e1 = 0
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
        nl = wlen[xx] + wlen[yy]
        if wlen[xx] == 0 and wlen[yy] == 0:
            steps_ee += 1
        elif wlen[xx] == 0 or wlen[yy] == 0:
            steps_e1 += 1
        if aw <= bw:
            pop_tail(xx, 0); insert(yy, xx, 0); wlen[xx] = nl; ext[xx] += 1
            if aw == bw:
                cut(yy, 0); pop_tail(yy, 1)
            else:
                width[yy] = bw - w
        else:
            pop_tail(yy, 1); insert(xx, yy, 1); wlen[yy] = nl; ext[yy] += 1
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
    for a in range(256):
        end = k + int(thin[a])
        while k < end:
            wdt = min(end - k, width[nid] - in_node)
            bands.append((k, wdt, bot_start[nid] + in_node, nid, a))
            in_node += wdt; k += wdt
            if in_node == width[nid]:
                nid = next(it, None); in_node = 0
    return dict(bands=bands, wlen=wlen, ext=ext, steps=steps, steps_ee=steps_ee, steps_e1=steps_e1,
                final_nodes=len(final_top), strips=strips,
                pieces=pieces, thin=thin, thin_base=thin_base)


def run(b):
    t0 = time.time()
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    nr = len(st)
    run_of = np.repeat(np.arange(nr, dtype=np.int64), ln)
    rk = mtf_run_ranks(by)
    out = dict(block=b.id, n=n, runs=nr, records=int(np.ceil(ln / 127).sum()))
    # MTF law check on a prefix of runs (O(256) per run): first 20000 runs
    lim = min(nr, 20000)
    chk, bad = mtf_law_check(by[:lim], rk[:lim])
    out['mtf_law_checked'] = chk
    out['mtf_law_bad'] = bad
    out['mtf_rank_hist'] = {str(k): int(v) for k, v in zip(*np.unique(np.minimum(rk, 32), return_counts=True))}
    # ---- retained set, D, I, psi, lf ----
    R = b.open_retained(LIMIT)
    m = int(R.sum())
    out['m'] = m
    psi = b.psi()
    lf = b.lf()
    C = b.C()
    # W0: f_s = C[c] + occ_c(pos) by per-byte running counts in run order == lf[pos]
    occ = np.zeros(nr, np.int64)
    for c in np.unique(by):
        ii = np.flatnonzero(by == c)
        occ[ii] = np.concatenate(([0], np.cumsum(ln[ii])[:-1]))
    f_runs = C[by].astype(np.int64) + occ
    out['W0_f_eq_lf_runs'] = bool(np.array_equal(f_runs, lf[st]))
    rows_d = np.flatnonzero(R)
    D = np.full(n, -1, np.int64); D[rows_d] = np.arange(m)
    rows_i = rows_d[np.argsort(L[rows_d], kind='stable')]
    I = np.full(n, -1, np.int64); I[rows_i] = np.arange(m)
    # per-byte counter I-rank: base[L[x]] + #retained rows of byte L[x] before x (one pass, per-byte state)
    thin = np.bincount(L[R], minlength=256)
    base = np.concatenate(([0], np.cumsum(thin)))[:256]
    Ipc = np.empty(m, np.int64)
    cnt = np.zeros(256, np.int64)
    Lr = L[rows_d]
    order = np.argsort(Lr, kind='stable')
    # rank within byte = position among same-byte retained rows in row order
    rank_in = np.empty(m, np.int64)
    rank_in[order] = np.arange(m) - base[Lr[order]]
    Ipc = base[Lr] + rank_in
    out['W0_I_eq'] = bool(np.array_equal(Ipc, I[rows_d]))
    out['W0_LF_R_Forder'] = bool(np.all(np.diff(lf[rows_i]) > 0))
    # F-bucket byte of each row (window 0 from counts): identifier F-class changes in D order
    F = np.repeat(np.arange(256, dtype=np.int64), np.bincount(L, minlength=256))
    idset = np.zeros(256, bool)
    for ch in b'0123456789abcdefABCDEF$-':
        idset[ch] = True
    rA = idset[F[rows_d]]
    out['rAid_rows'] = int(rA.sum())
    out['rAid_class_changes_D'] = int(np.count_nonzero(np.diff(rA.astype(np.int8)) != 0))
    # ---- LIT: literal(x) = psi(x) in R; distance of psi(x)'s run from x's run ----
    y = psi[rows_d]
    lit = R[y]
    out['literal_rows'] = int(lit.sum())
    dep = run_of[y] - run_of[rows_d]
    out['LIT_run_dist_frac_le'] = frac_le(dep)
    out['LIT_run_dist_q'] = quant(dep)
    out['LIT_future_frac'] = round(float(np.count_nonzero(dep > 0)) / m, 6)
    # same-byte run distance: index of psi(x)'s run among byte-c runs minus the number of byte-c runs before x's run
    c_of = F[rows_d]
    crun_idx = np.full(nr, -1, np.int64)
    nb_before = np.zeros((256,), np.int64)
    # number of byte-c runs strictly before run k, for c = c_of: via per-byte sorted run lists
    runs_by_c = {}
    for c in np.unique(by):
        ii = np.flatnonzero(by == c)
        runs_by_c[int(c)] = ii
        crun_idx[ii] = np.arange(len(ii))
    kx = run_of[rows_d]
    before = np.empty(m, np.int64)
    for c in np.unique(c_of):
        sel = np.flatnonzero(c_of == c)
        lst = runs_by_c.get(int(c), np.zeros(0, np.int64))
        before[sel] = np.searchsorted(lst, kx[sel], 'left')
    # psi(x)'s run is a byte-c run (L[psi x] = F[x] = c): its index among byte-c runs
    cy = crun_idx[run_of[y]]
    assert np.all(by[run_of[y]] == c_of)
    # signed same-byte-run offset: 0 = the first byte-c run at or after x's run; -1 = the latest byte-c run before it
    cdep = cy - before
    out['LIT_samebyte_run_off_frac'] = {
        'prev1(-1)': round(float(np.count_nonzero(cdep == -1)) / m, 6),
        'cur_or_next(0)': round(float(np.count_nonzero(cdep == 0)) / m, 6),
        'within+-1': round(float(np.count_nonzero((cdep >= -1) & (cdep <= 1))) / m, 6),
        'within+-2': round(float(np.count_nonzero((cdep >= -2) & (cdep <= 2))) / m, 6),
        'within+-4': round(float(np.count_nonzero((cdep >= -4) & (cdep <= 3))) / m, 6),
        'within+-16': round(float(np.count_nonzero((cdep >= -16) & (cdep <= 15))) / m, 6),
    }
    out['LIT_samebyte_run_off_q'] = quant(cdep)
    # identifier literal rows (rA_id class): same distances
    sel = rA & lit
    out['LIT_rAid_literal_rows'] = int(sel.sum())
    out['LIT_rAid_run_dist_frac_le'] = frac_le(dep[sel])
    # ---- PIDX: run containing the strip image start f_s, relative to the strip's run ----
    thick_runs = np.flatnonzero(ln > LIMIT)
    fs = lf[st[thick_runs]]
    dpx = run_of[fs] - thick_runs
    out['strips_maximal_thick_runs'] = int(len(thick_runs))
    out['PIDX_run_dist_frac_le'] = frac_le(dpx)
    out['PIDX_run_dist_q'] = quant(dpx)
    out['PIDX_future_frac'] = round(float(np.count_nonzero(dpx > 0)) / max(1, len(dpx)), 6)
    # ---- PATH: max run distance over each retained row's whole forward path (times sa[x]+1 .. sa[x]+len) ----
    isa = b.isa()
    rt = run_of[isa]                       # run index of the row at each time
    trows, tt, lens = b.tour(R)            # retained rows in time order (oracle), return lengths
    rt_next = np.append(rt[1:], rt[:1])    # value at time t+1 (cyclic)
    mx = np.maximum.reduceat(rt_next, tt)
    mn = np.minimum.reduceat(rt_next, tt)
    r0 = run_of[trows]
    pathdep = np.maximum(mx - r0, r0 - mn)
    pd = np.empty(n, np.int64); pd[trows] = pathdep
    pd_d = pd[rows_d]
    tl = np.empty(n, np.int64); tl[trows] = lens
    tl_d = tl[rows_d]
    out['PATH_maxdist_frac_le'] = frac_le(pd_d)
    out['PATH_maxdist_q'] = quant(pd_d)
    out['PATH_nonliteral_maxdist_frac_le'] = frac_le(pd_d[tl_d > 1])
    out['retlen_eq1_eq_literal'] = bool(np.array_equal(tl_d == 1, lit))
    # ---- BAND: Open's sealed bands (exact replay) ----
    rp = open_replay(b, R)
    bands = rp['bands']
    out['open_steps'] = rp['steps']
    out['open_steps_empty_empty'] = rp['steps_ee']
    out['open_steps_one_empty'] = rp['steps_e1']
    out['open_bands'] = len(bands)
    out['open_final_nodes'] = rp['final_nodes']
    k0 = np.array([q[0] for q in bands], np.int64)
    wd = np.array([q[1] for q in bands], np.int64)
    dst = np.array([q[2] for q in bands], np.int64)
    nd = np.array([q[3] for q in bands], np.int64)
    wl = np.array([rp['wlen'][q] for q in nd], np.int64)
    ext = np.array([rp['ext'][q] for q in nd], np.int64)
    # functional check: D -> I map of bands equals the oracle successor I-rank
    succ = np.empty(n, np.int64); succ[trows] = np.roll(trows, -1)
    fDI = I[succ[rows_d]]
    g = np.empty(m, np.int64)
    for a0, w0, d0 in zip(k0.tolist(), wd.tolist(), dst.tolist()):
        g[d0:d0 + w0] = np.arange(a0, a0 + w0)
    out['open_bands_eq_oracle'] = bool(np.array_equal(g, fDI))
    # band-level locality: max over band rows of path distance; boundary rows' first-step distance
    band_of_D = np.empty(m, np.int64)
    for j, (d0, w0) in enumerate(zip(dst.tolist(), wd.tolist())):
        band_of_D[d0:d0 + w0] = j
    bmax = np.zeros(len(bands), np.int64)
    np.maximum.at(bmax, band_of_D, pd_d)
    # boundary: the D-neighbours just outside the band, their first-step distance (|dep|)
    adep = np.abs(dep)
    left_nb = np.where(dst > 0, adep[np.maximum(dst - 1, 0)], 0)
    right_nb = np.where(dst + wd < m, adep[np.minimum(dst + wd, m - 1)], 0)
    bloc = np.maximum(bmax, np.maximum(left_nb, right_nb))
    out['BAND_open_local_frac_le'] = frac_le(bloc)
    # weights: rows (visits) and node extensions (elimination steps attributed to the extended node)
    out['BAND_open_local_rows_frac_le'] = {str(w): round(float(wd[bloc <= w].sum()) / m, 6) for w in WS}
    # each node's extension count is shared by its bands; attribute to the node once (first band)
    first_band_of_node = np.zeros(len(bands), bool)
    _, fi = np.unique(nd, return_index=True)
    first_band_of_node[fi] = True
    node_local = {}
    for w in WS:
        # node is local iff all of its bands are local
        loc = np.ones(rp['final_nodes'] + len(rp['wlen']), bool)
        bad = nd[bloc > w]
        loc[bad] = False
        node_local[str(w)] = round(float(ext[first_band_of_node & loc[nd]].sum()) / max(1, rp['steps']), 6)
    out['BAND_open_local_steps_frac_le'] = node_local
    out['BAND_open_literal'] = int(np.count_nonzero(wl == 0))
    out['BAND_open_literal_local_frac_le'] = frac_le(bloc[wl == 0])
    # ---- maximal bands: constant (translation, word) in D -> I; word equality via the oracle lcp ----
    lcp = np.append(b.lcp.astype(np.int64), 0)
    # LCP of D-consecutive retained rows x_d < x_{d+1}: min lcp over (x_d, x_{d+1}] (segment [x_d+1, x_{d+1}+1))
    seg = np.minimum.reduceat(lcp, rows_d + 1)[:-1]
    same = (np.diff(fDI) == 1) & (tl_d[1:] == tl_d[:-1]) & (seg >= tl_d[:-1])
    out['maximal_bands'] = int(1 + np.count_nonzero(~same))
    brk = np.concatenate(([True], ~same))
    mb_id = np.cumsum(brk) - 1
    nmb = int(mb_id[-1] + 1)
    mbmax = np.zeros(nmb, np.int64)
    np.maximum.at(mbmax, mb_id, pd_d)
    starts = np.flatnonzero(brk)
    ends = np.append(starts[1:], m)
    lnb = np.where(starts > 0, adep[np.maximum(starts - 1, 0)], 0)
    rnb = np.where(ends < m, adep[np.minimum(ends, m - 1)], 0)
    mbloc = np.maximum(mbmax, np.maximum(lnb, rnb))
    out['BAND_maximal_local_frac_le'] = frac_le(mbloc)
    out['BAND_maximal_local_rows_frac_le'] = {
        str(w): round(float((ends - starts)[mbloc <= w].sum()) / m, 6) for w in WS}
    # bucket-boundary breaks (window 0 from counts): maximal-band breaks where F changes between D-neighbours
    fb = F[rows_d]
    out['maximal_breaks_at_bucket_change'] = int(np.count_nonzero((~same) & (fb[1:] != fb[:-1])))
    out['maximal_breaks_total'] = int(np.count_nonzero(~same))
    # first-step classification of maximal-band breaks between D-neighbours in one F bucket
    inb = fb[1:] == fb[:-1]
    adj = rows_d[1:] == rows_d[:-1] + 1
    l0, l1 = lit[:-1], lit[1:]
    out['pairs_same_bucket'] = int(inb.sum())
    out['pairs_same_bucket_both_literal'] = int((inb & l0 & l1).sum())
    out['pairs_same_bucket_both_literal_adjacent'] = int((inb & l0 & l1 & adj).sum())
    out['breaks_same_bucket_both_literal_adjacent'] = int((inb & l0 & l1 & adj & ~same).sum())
    out['breaks_same_bucket_both_literal'] = int((inb & l0 & l1 & ~same).sum())
    out['breaks_same_bucket_mixed_literal'] = int((inb & (l0 != l1) & ~same).sum())
    out['pairs_same_bucket_mixed_literal'] = int((inb & (l0 != l1)).sum())
    out['secs'] = round(time.time() - t0, 1)
    # per-run arrays for the window analysis
    thinrun = ln <= LIMIT
    # LITU per run: all rows literal (rows of thin runs are retained); primary row ignored
    lit_row = np.zeros(n, bool); lit_row[rows_d] = lit
    lit_cnt = np.add.reduceat(lit_row.astype(np.int64), st)
    # band start at the run head (maximal bands): D-rank of the run head is a maximal-band start
    head_is_start = np.zeros(nr, bool)
    hd = D[st]
    okh = hd >= 0
    head_is_start[okh] = brk[hd[okh]]
    any_start = np.zeros(nr, bool)
    sd = rows_d[starts]
    any_start[np.unique(run_of[sd])] = True
    arrays = dict(by=by.astype(np.int16), ln=ln.astype(np.int32), rk=rk, thinrun=thinrun,
                  litu=(lit_cnt == ln) & thinrun, litn=(lit_cnt == 0) & thinrun,
                  head_start=head_is_start, any_start=any_start,
                  runpath=np.maximum.reduceat(np.where(R, pd, 0), st))
    return out, arrays


def main(outdir, ids):
    for i in ids:
        b = B.load(i)
        out, arrays = run(b)
        np.savez_compressed(f'{outdir}/runs_{i:03d}.npz', **arrays)
        print(json.dumps(out), flush=True)


if __name__ == '__main__':
    main(sys.argv[1], [int(a) for a in sys.argv[2:]])
