"""R5 qfree-consumer, consumer (B): Q-free chase over a row-level move structure for all r runs, counts.

Row-coordinate psi move structure (ANALYSIS ORACLES lf/sa/isa/lcp for checks and counting only):
  pieces = F-images of all maximal L runs, the primary's thick run split [s,p) {p} [p+1,s+w) as Open does;
  F order = stable sort of runs by byte; f_k = C[c] + rank; checked f_k == lf[pos_k].
  thin piece (run <= 16 or {p}): an R row x (as an F row) in it is a LITERAL visit: x' = pos_k + (x - f_k).
  thick piece: R rows in it start non-literal paths; Open's band rule (row-adjacent, equal word length, rigid
  younger path, same terminating bucket) gives bands; every band lies inside one thick first piece (checked).
Variants:
  B1: r-piece table + per-thick-piece band list; non-literal visit = band record + terminal thin-piece step
      (terminal F row y = LF(psiR x)) + window for x'.
  B2: entries of psiR in row coordinates: literal entries = thin pieces restricted to R rows; non-literal
      entries = (band, terminal thin piece) pairs; each entry is one translation x -> x' (checked); one window
      load per visit. B2min = minimal translation+word pieces in row coordinates (oracle lcp for word equality).
Windows: an image (thin run, band terminal interval, B2 entry image) must hold <= 3 interior starts of the
  searched start set; counted unbalanced, then balanced by the P9.3 rule (cut at every 3rd interior start,
  cascade until stable).
Residency: table bytes per block at 12 / 16 B records; LRU line misses of the chase in tour order, 256 KiB 4-way
  and 32 KiB 8-way: Open links (4 B per D-rank) vs B2 window loads vs B1 loads.
Output: one JSON line per block."""
import sys, json, csv
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B
from qfa import lru_misses, COSTS

LIMIT = 16


def split_runs(b):
    st, ln, ch = b.runs()
    p = b.p
    k = np.searchsorted(st, p, side='right') - 1
    pos, w, c = st.astype(np.int64), ln.astype(np.int64), ch.astype(np.int64)
    thin = w <= LIMIT
    if w[k] > LIMIT:
        s, ww = pos[k], w[k]
        parts = [(s, p - s, False), (p, 1, True), (p + 1, s + ww - p - 1, False)]
        parts = [x for x in parts if x[1] > 0]
        pos = np.concatenate((pos[:k], [x[0] for x in parts], pos[k + 1:]))
        w = np.concatenate((w[:k], [x[1] for x in parts], w[k + 1:]))
        c = np.concatenate((c[:k], [c[k]] * len(parts), c[k + 1:]))
        thin = np.concatenate((thin[:k], [x[2] for x in parts], thin[k + 1:]))
    return pos, w, c, thin


def interior(starts_sorted, lo, hi):
    """number of starts s with lo < s < hi"""
    return np.searchsorted(starts_sorted, hi, side='left') - np.searchsorted(starts_sorted, lo, side='right')


def balance(dom, img, wid, need, starts_extra=None, maxround=60):
    """P9.3 rule on pieces (dom start, img start, width); need: bool mask of pieces whose image must be
    balanced (<= 3 interior starts of the domain start set). Splits keep the translation; a sub-piece
    inherits `need`. Returns (pieces, rounds)."""
    dom = dom.copy(); img = img.copy(); wid = wid.copy(); need = need.copy()
    rounds = 0
    while rounds < maxround:
        S = np.sort(dom if starts_extra is None else np.concatenate((dom, starts_extra)))
        lo = np.searchsorted(S, img, side='right'); hi = np.searchsorted(S, img + wid, side='left')
        k = hi - lo
        bad = need & (k >= 4)
        if not bad.any():
            break
        rounds += 1
        bi = np.flatnonzero(bad)
        ncut = k[bi] // 3
        # cut positions u_{3j}, j = 1..ncut  (S index lo + 3j - 1)
        rep = np.repeat(bi, ncut)
        j = np.arange(int(ncut.sum())) - np.repeat(np.cumsum(ncut) - ncut, ncut) + 1
        u = S[np.repeat(lo[bi], ncut) + 3 * j - 1]
        # new pieces: for each bad piece, segments [img, u1), [u1, u2), ..., [u_last, img+wid)
        cut_img = u
        cut_dom = dom[rep] + (u - img[rep])
        keep = ~bad
        # first segments shrink
        first_end = np.full(len(dom), -1, np.int64)
        # build all segments
        starts_img = np.concatenate((img[bi], cut_img))
        starts_dom = np.concatenate((dom[bi], cut_dom))
        owner = np.concatenate((bi, rep))
        o = np.lexsort((starts_img, owner))
        starts_img, starts_dom, owner = starts_img[o], starts_dom[o], owner[o]
        ends = np.empty_like(starts_img)
        same = owner[1:] == owner[:-1]
        ends[:-1] = np.where(same, starts_img[1:], img[owner[:-1]] + wid[owner[:-1]])
        ends[-1] = img[owner[-1]] + wid[owner[-1]]
        dom = np.concatenate((dom[keep], starts_dom)); img = np.concatenate((img[keep], starts_img))
        wid = np.concatenate((wid[keep], ends - starts_img)); need = np.concatenate((need[keep], need[owner]))
        assert np.all(wid > 0)
    return dict(pieces=int(len(dom)), rounds=rounds, dom=dom, img=img, wid=wid)


def run(i, sim=True):
    b = B.load(i); n = b.n; L = b.L; p = b.p
    sa = b.sa.astype(np.int64); lf = b.lf(); lcp = b.lcp.astype(np.int64)
    pos, w, c, thin = split_runs(b)
    r = len(pos)
    Ford = np.argsort(c, kind='stable')
    fs = np.concatenate(([0], np.cumsum(w[Ford])))[:-1]        # F starts in F order
    f = np.empty(r, np.int64); f[Ford] = fs
    assert np.all(f == lf[pos])
    out = dict(block=i, n=int(n), r_pieces=int(r), r_runs=int(len(b.runs()[0])), thin_pieces=int(thin.sum()),
               thick_pieces=int((~thin).sum()))
    # piece of each F row (F order index) and run index
    kind_F = thin[Ford]
    # ---- unbalanced interior counts of images (L runs) w.r.t. all F starts
    k_int = interior(fs, pos, pos + w)
    out['img_interior_hist_thin'] = np.bincount(np.minimum(k_int[thin], 16), minlength=17).astype(int).tolist()
    out['img_interior_hist_thick'] = np.bincount(np.minimum(k_int[~thin], 64), minlength=65).astype(int).tolist()
    out['img_interior_mean_thin'] = float(k_int[thin].mean()); out['img_interior_mean_thick'] = float(k_int[~thin].mean())
    # full balancing (all images: what P8-style band construction over these pieces needs)
    bal_all = balance(f, pos, w, np.ones(r, bool))
    out['bal_all_pieces'] = bal_all['pieces']; out['bal_all_rounds'] = bal_all['rounds']
    # thin-only balancing (what the B1 chase needs for literal steps)
    bal_thin = balance(f, pos, w, thin.copy())
    out['bal_thin_pieces'] = bal_thin['pieces']; out['bal_thin_rounds'] = bal_thin['rounds']
    # ---- retained rows, tour, bands (same rule as qfa.py)
    R = b.open_retained(LIMIT)
    rowsR = np.flatnonzero(R); m = len(rowsR)
    tR = sa[rowsR]
    order = np.argsort(tR, kind='stable')
    succD = np.empty(m, np.int64); succD[order] = np.roll(order, -1)
    wl = (tR[succD] - tR) % n
    succ_row = rowsR[succD]
    # domain piece of each R row as an F row
    kF = np.searchsorted(fs, rowsR, side='right') - 1           # F-order piece index
    litR = kind_F[kF]                                            # literal iff F row lies in a thin image
    assert np.all(litR == (wl == 1))
    out['m'] = int(m); out['literal_visits'] = int(litR.sum())
    # literal law: x' = pos + (x - f) of the piece
    runk = Ford[kF]
    assert np.all(succ_row[litR] == pos[runk[litR]] + (rowsR[litR] - f[runk[litR]]))
    # bands (row-adjacent rule + terminal bucket)
    st0, ln0, _ = b.runs()
    head = np.zeros(n, bool); head[st0] = True
    isa = b.isa()
    Ht = head[isa].astype(np.int64)
    CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    hc = CH[tR[1:] + wl[1:]] - CH[tR[1:] + 1]
    tb = L[succ_row]
    same = (rowsR[1:] == rowsR[:-1] + 1) & (wl[:-1] == wl[1:]) & (hc == 0) & (tb[:-1] == tb[1:])
    bst = np.concatenate(([True], ~same)); bid = np.cumsum(bst) - 1
    nb = int(bst.sum()); d0 = np.flatnonzero(bst); h = np.diff(np.append(d0, m))
    out['bands'] = nb; out['bands_open'] = int(COSTS[i]['bands'])
    nonlit_band = wl[d0] > 1
    out['bands_nonlit'] = int(nonlit_band.sum())
    # bands inside one first piece
    kF_first = kF[d0]; kF_last = kF[d0 + h - 1]
    # non-literal bands lie inside one (thick) first piece; literal bands may span several thin images
    out['nonlit_bands_in_one_first_piece'] = bool(np.all((kF_first == kF_last)[nonlit_band]))
    out['nonlit_first_piece_thick'] = bool(np.all(~kind_F[kF_first[nonlit_band]]))
    out['lit_bands_multi_piece'] = int(((kF_first != kF_last) & ~nonlit_band).sum())
    # bands per thick piece (non-literal bands)
    nl = np.flatnonzero(nonlit_band)
    bpp = np.bincount(kF_first[nl], minlength=r)[~kind_F]
    out['thick_piece_band_hist'] = np.bincount(np.minimum(bpp, 16), minlength=17).astype(int).tolist()
    out['nonlit_visits'] = int((~litR).sum())
    # visits by number of bands in their first piece (search length)
    bpp_full = np.bincount(kF_first[nl], minlength=r)
    v_b = bpp_full[kF[~litR]]
    out['nonlit_visits_by_piece_bands'] = np.bincount(np.minimum(v_b, 16), minlength=17).astype(int).tolist()
    # ---- B1 terminal step: y = LF(psiR x); terminal piece thin; interval of a band = [y0, y0 + h)
    y = lf[succ_row]
    ky = np.searchsorted(fs, y, side='right') - 1
    assert np.all(kind_F[ky[~litR]])                             # terminal F row lies in a thin image
    # band terminal F rows consecutive (rigid path) for non-literal bands
    y0 = y[d0]
    # rigid terminal interval: y(d0 + k) = y0 + k inside every band
    assert np.all(y == np.repeat(y0, h) + (np.arange(m) - np.repeat(d0, h)))
    # terminal interval interior starts (w.r.t. F starts) for non-literal bands
    ti = interior(fs, y0[nl], y0[nl] + h[nl])
    out['band_term_interior_hist'] = np.bincount(np.minimum(ti, 16), minlength=17).astype(int).tolist()
    # ---- B2 entries: literal entries = thin piece (per F piece); non-literal = (band, terminal piece)
    key_lit = kF                                                  # literal: piece id
    key = np.where(litR, kF, -(bid * (r + 1) + ky) - 1)
    brk = np.concatenate(([True], key[1:] != key[:-1]))
    e_id = np.cumsum(brk) - 1; ne = int(brk.sum())
    e0 = np.flatnonzero(brk); eh = np.diff(np.append(e0, m))
    out['B2_entries'] = ne; out['B2_entries_lit'] = int(litR[e0].sum()); out['B2_entries_nonlit'] = int((~litR[e0]).sum())
    # each B2 entry is one translation x -> x' in row space
    tr = succ_row - rowsR
    assert np.all(tr == np.repeat(tr[e0], eh))
    # B2min: minimal translation+word pieces in row coordinates (D-consecutive R rows)
    # word equal iff equal length and lcp of rotations over (x, x2] >= length (oracle)
    # min lcp over rows x+1..x2 via a sparse table would be heavy; rows between D-consecutive R rows are few:
    # min lcp over rows rowsR[k]+1 .. rowsR[k+1] (segments [rowsR[k]+1, rowsR[k+1]+1) of lcp padded by one)
    seg_min = np.minimum.reduceat(np.append(lcp, 0), rowsR + 1)[:m - 1]
    weq = (wl[1:] == wl[:-1]) & (seg_min >= wl[:-1])
    teq = tr[1:] == tr[:-1]
    out['B2min_entries'] = int(1 + np.sum(~(weq & teq)))
    # ---- B2 window balance: image of entry e = [succ_row(e0), succ_row(e_last)] within one thin run
    es = rowsR[e0]                                                # entry domain start (F row)
    ilo = succ_row[e0]; ihi = succ_row[e0 + eh - 1] + 1
    Ssorted = np.sort(es)
    ki = interior(Ssorted, ilo, ihi)
    out['B2_img_interior_hist'] = np.bincount(np.minimum(ki, 16), minlength=17).astype(int).tolist()
    # balance B2 entries: treat entry as a piece with dom = es, img = ilo, width = ihi - ilo (images inside thin runs,
    # translation per entry; splitting at image position u maps to domain es + (u - ilo) which is an R row because
    # the entry is one translation over R rows)
    bal_b2 = balance(es, ilo, ihi - ilo, np.ones(ne, bool))
    out['B2_bal_entries'] = bal_b2['pieces']; out['B2_bal_rounds'] = bal_b2['rounds']
    # ---- sizes
    out['links_bytes_open'] = int(4 * m)
    out['B2_bytes_8'] = int(8 * bal_b2['pieces'])
    out['B2_bytes_12'] = int(12 * bal_b2['pieces']); out['B2_bytes_16'] = int(16 * bal_b2['pieces'])
    out['B1_bytes_12'] = int(12 * bal_thin['pieces'] + 16 * out['bands_nonlit'])
    out['B1_bytes_16'] = int(16 * bal_thin['pieces'] + 16 * out['bands_nonlit'])
    out['P8_table_bytes_12'] = int(12 * bal_all['pieces'])
    # ---- LRU of the chase in tour order
    if sim:
        tourD = order                                             # D-ranks in time order
        lines_open = ((tourD * 4) >> 6).tolist()
        # B2: entry of each visit (balanced entries: recompute entry of each R row by domain search)
        ob = np.argsort(bal_b2['dom'], kind='stable')
        bd = bal_b2['dom'][ob]; bimg = bal_b2['img'][ob]
        bptr = np.searchsorted(bd, bimg, side='right') - 1        # window base: entry containing image start
        eidx = np.searchsorted(bd, rowsR, side='right') - 1       # balanced entry of each R row
        # window must reach the entry of x' within 3 steps (balanced)
        assert np.all(eidx[succD] - bptr[eidx] <= 3) and np.all(eidx[succD] >= bptr[eidx])
        out['B2_window_steps_hist'] = np.bincount(eidx[succD] - bptr[eidx], minlength=4).astype(int).tolist()
        res = {}
        for rs in (8, 12, 16):
            base = bptr[eidx[tourD]]                              # visit t loads window of its entry
            wa = (base * rs) >> 6; wb = ((base + 3) * rs + rs - 1) >> 6
            seq = np.stack((wa, wb), 1).ravel().tolist()
            res[f'B2_{rs}'] = seq
        # 32 B records with the 3 following starts inlined (P10 Mv32 style): one line per visit, at entry(x_t)
        res['B2_32inl'] = ((eidx[tourD] * 32) >> 6).tolist()
        out['B2_bytes_32'] = int(32 * bal_b2['pieces'])
        # B1: literal visit -> window at thin piece ptr (pieces in F order, thin-balanced); non-literal: band rec,
        # terminal window, x' window
        bt = np.sort(bal_thin['dom'])
        pidx = np.searchsorted(bt, rowsR, side='right') - 1       # balanced piece of each R row as F row
        pidy = np.searchsorted(bt, y, side='right') - 1           # piece of terminal F row
        OFF_B = 1 << 40
        for rs in (12,):
            seq = []
            tgt = pidx[succD]
            win = lambda k: (int(k * rs) >> 6, int((k + 3) * rs + rs - 1) >> 6)   # same 4-record window as B2
            for t in range(m):
                d = tourD[t]
                if litR[d]:
                    seq.extend(win(tgt[d]))
                else:
                    seq.append(OFF_B + ((int(bid[d]) * 16) >> 6))
                    seq.extend(win(pidy[d]))
                    seq.extend(win(tgt[d]))
            res[f'B1_{rs}'] = seq
        out['lru'] = {}
        for name, seq in [('open', lines_open)] + list(res.items()):
            out['lru'][name] = dict(touches=len(seq), l2=lru_misses(seq, 1024, 4), l1=lru_misses(seq, 64, 8))
    return out


if __name__ == '__main__':
    for a in sys.argv[1:]:
        o = run(int(a))
        print(json.dumps(o), flush=True)
