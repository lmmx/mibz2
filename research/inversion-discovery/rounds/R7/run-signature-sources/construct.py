"""R7 run-signature-sources, count 5: construction-side sharing beyond Open's own bands.

A window partner y' = y - D of a retained row y (W = 1, nearest earlier equal (byte, width) run) can
only add construction sharing if the two band paths are in DIFFERENT bands; inside one band Open
already composes the path once. Definitions (census-tour s1, forward direction):
  band rows z_a (R, D-rank a) -> return row psiR(z_a) = y; G(a) = q-rank of y (order of R by (L byte, row));
  maximal band = maximal run of D-consecutive a, a+1 with equal forward word and G(a+1) = G(a) + 1.
Here the pair (y, y') is mapped to its band rows a = D(LF_R(y)), a' = D(LF_R(y')) (backward first
return = the band row whose word ends at y). Same maximal band <=> a, a' in the same maximal run.
Counted for retained y with partner depth k >= w(y) (whole backward word inside the left-context
agreement; oracle depth) and w >= 2 (non-literal words):
  rows, word bytes (sum of w), split by same / different maximal band.
ANALYSIS ONLY (oracles sa, lf, lcp, T).
"""
import sys, json
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R7/run-signature-sources")
import blocks as B
from wincount import classes, prev_same, depth_pairs


def run_block(bid):
    b = B.load(bid)
    st, ln, by = b.runs()
    r = len(st)
    lf = b.lf()
    R = b.open_retained()
    sa = b.sa.astype(np.int64)
    rows = np.flatnonzero(R)                       # D order = row order on R
    m = len(rows)
    Drank = np.full(b.n, -1, np.int64); Drank[rows] = np.arange(m)
    # q-rank: order of R by (L byte, row)
    qo = np.lexsort((rows, b.L[rows]))
    qrank = np.full(b.n, -1, np.int64); qrank[rows[qo]] = np.arange(m)
    # backward first return LF_R(y) and its length w(y)
    w = np.zeros(m, np.int64); back = np.zeros(m, np.int64)
    act = np.arange(m); y = rows.astype(np.int64).copy()
    for j in range(1, 1 << 17):
        y = lf[y]
        hit = R[y]
        w[act[hit]] = j; back[act[hit]] = y[hit]
        act, y = act[~hit], y[~hit]
        if len(act) == 0:
            break
    # forward data per band row a (D order): return row psiR(z_a) and word length l_a
    psiR_of = np.full(b.n, -1, np.int64); psiR_of[back] = rows          # back(y) = z_a  <=> psiR(z_a) = y
    l_of = np.zeros(b.n, np.int64); l_of[back] = w
    ret = psiR_of[rows]; la = l_of[rows]
    G = qrank[ret]
    # word equality of D-adjacent band rows: equal length and LCP(rows a, a+1) >= l
    lcp = b.lcp.astype(np.int64)
    lcpp = np.append(lcp, 0)
    idx = np.append(rows[:-1] + 1, rows[-1] + 1)
    mins = np.minimum.reduceat(lcpp, idx)[:m - 1]       # min lcp over (rows[i], rows[i+1]]
    eqw = (la[1:] == la[:-1]) & (mins >= la[:-1])
    join = eqw & (G[1:] == G[:-1] + 1)
    band_id = np.concatenate(([0], np.cumsum(~join)))                  # maximal band id per D-rank a
    nbands = int(band_id[-1] + 1)
    # W = 1 partners
    v = (by.astype(np.uint32) << 20) | np.minimum(ln, (1 << 20) - 1).astype(np.uint32)
    cls = classes(v[:, None])
    prev = prev_same(cls)
    run_of = np.repeat(np.arange(r), ln)
    jr = run_of[rows]
    ok = prev[jr] >= 0
    yy = rows[ok]
    yp = yy - (st[jr[ok]] - st[prev[jr[ok]]])
    k, _, _ = depth_pairs(b.L, lf, R, yy, yp)
    wy = w[Drank[yy]]
    full = (k >= wy) & (wy >= 2) & R[yp]
    a = Drank[back[Drank[yy]]]
    ap = np.where(R[yp], Drank[back[np.maximum(Drank[yp], 0)]], -1)
    same = full & (band_id[a] == band_id[np.maximum(ap, 0)])
    diff = full & ~same
    # per maximal band: all non-literal rows certified across bands? (necessary for a whole-band mirror)
    a_all = Drank[back[np.arange(m)]]                 # band row of each return row (by D-rank of y)
    is_diff = np.zeros(m, bool); is_diff[Drank[yy][diff]] = True
    nonlit = w >= 2
    bid_y = band_id[a_all]
    tot = np.bincount(bid_y[nonlit], minlength=nbands)
    good = np.bincount(bid_y[nonlit & is_diff], minlength=nbands)
    full_mirror = (tot > 0) & (good == tot)
    wl = np.zeros(nbands, np.int64); np.maximum.at(wl, bid_y, w)
    rec_extra = dict(nonlit_bands=int((tot > 0).sum()), mirror_bands=int(full_mirror.sum()),
                     mirror_band_wordlen=int(wl[full_mirror].sum()), nonlit_band_wordlen=int(wl[tot > 0].sum()),
                     mirror_band_rows=int(tot[full_mirror].sum()),
                     touched_band_wordlen=int(wl[(good > 0)].sum()), touched_bands=int((good > 0).sum()))
    # decoder-side certification walks: every non-literal row with a constructed partner in ANOTHER band is a
    # candidate; a try walks min(k, w) + 1 target steps (until the first mismatch, or the whole word);
    # 'until success' tries a band's candidates in D order and stops at the first success
    cand = (wy >= 2) & R[yp]
    cand &= band_id[a] != band_id[np.maximum(ap, 0)]
    ca = band_id[a[cand]]; cst = np.minimum(k[cand], wy[cand]) + 1; csu = k[cand] >= wy[cand]
    od = np.lexsort((a[cand], ca)); ca, cst, csu = ca[od], cst[od], csu[od]
    steps_all = int(cst.sum()); steps_until = 0; succ_bands = 0; first_steps = 0; first_succ = 0
    if len(ca):
        brk = np.flatnonzero(np.diff(ca)) + 1
        for g_st, g_su in zip(np.split(cst, brk), np.split(csu, brk)):
            first_steps += int(g_st[0]); first_succ += int(g_su[0])
            hit = np.flatnonzero(g_su)
            if len(hit):
                steps_until += int(g_st[:hit[0] + 1].sum()); succ_bands += 1
            else:
                steps_until += int(g_st.sum())
    rec_extra.update(cand_rows=int(cand.sum()), cand_bands=int(len(np.unique(ca))), steps_all=steps_all,
                     steps_until=steps_until, succ_bands=succ_bands, first_steps=first_steps, first_succ=first_succ)
    rec = dict(block=bid, n=b.n, m=m, maximal_bands=nbands, nonlit_rows=int((w >= 2).sum()),
               nonlit_word_bytes=int(w[w >= 2].sum()),
               full_rows=int(full.sum()), full_bytes=int(wy[full].sum()),
               same_band_rows=int(same.sum()), same_band_bytes=int(wy[same].sum()),
               diff_band_rows=int(diff.sum()), diff_band_bytes=int(wy[diff].sum()),
               diff_band_bands=int(len(np.unique(band_id[a[diff]]))), **rec_extra)
    print(json.dumps(rec), flush=True)


if __name__ == "__main__":
    for bid in [int(x) for x in sys.argv[1].split(",")]:
        run_block(bid)
