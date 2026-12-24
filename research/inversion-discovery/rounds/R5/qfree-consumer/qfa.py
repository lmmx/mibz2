"""R5 qfree-consumer, consumer (A): inverse-G wiring in a second thin pass (1b), counts.

For each block (ANALYSIS ORACLES sa/isa used for counting only):
  R, D-rank (row order), I-rank (order by (L byte, row)), tour successor, word length;
  bands = row-adjacent R rows with equal word length, rigid younger path (no L-run head at steps 1..w-1),
  same terminating bucket  (= P8's native band rule = Open's sealed bands; compared with block-costs.tsv);
  G(d) = I-rank of the successor of D-rank d (Open's band IET tau); asserted G(d+1) = G(d)+1 inside a band.
1b law checked: for every R row x (L order), links[G^-1(I(x))] = code | D(x) equals Open's links[D(z)] =
  code(z) | D(psiR(z)).
Counts: per-bucket bands, D-contiguous band transitions, band runs (maximal D-contiguous write segments),
  thin entries (thin runs + split primary), straddles, store segments, blind-store-safe segments,
  band-run lengths (rows, thin entries); LRU line misses of the link writes in Open's wiring order
  (bucket, I) vs the 1b order (row order), 32 KiB 8-way and 256 KiB 4-way, 64 B lines.
Output: one JSON line per block."""
import sys, json, csv
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

COSTS = {}
with open('/home/user/mibz2/research/cost-map/results/block-costs.tsv') as f:
    for r in csv.DictReader(f, delimiter='\t'):
        COSTS[int(r['block'])] = r


def lru_misses(lines, nsets, ways):
    """set-associative LRU; lines: iterable of line ids (ints). returns misses."""
    sets = [[] for _ in range(nsets)]
    miss = 0
    last = -1
    for ln in lines:
        if ln == last:
            continue
        last = ln
        s = sets[ln % nsets]
        try:
            s.remove(ln)
        except ValueError:
            miss += 1
            if len(s) >= ways:
                s.pop(0)
        s.append(ln)
    return miss


def seg_lines(starts, lens, esize):
    """line ids touched by consecutive segments [start, start+len) of esize-byte entries, in order."""
    a = (starts * esize) >> 6
    b = ((starts + lens) * esize - 1) >> 6
    cnt = b - a + 1
    tot = int(cnt.sum())
    base = np.repeat(a, cnt)
    off = np.arange(tot) - np.repeat(np.cumsum(cnt) - cnt, cnt)
    return (base + off).tolist()


def run(i, limit=16, sim=True):
    b = B.load(i); n = b.n; L = b.L; p = b.p
    sa = b.sa.astype(np.int64); isa = b.isa()
    st, ln, ch = b.runs()
    R = b.open_retained(limit)
    rowsR = np.flatnonzero(R)                       # D order
    m = len(rowsR)
    tR = sa[rowsR]
    order = np.argsort(tR, kind='stable')           # tour order of D-ranks
    succD = np.empty(m, np.int64); succD[order] = np.roll(order, -1)
    w = (tR[succD] - tR) % n; w[w == 0] = n          # word length (single-row cycle impossible here)
    Lr = L[rowsR].astype(np.int64)
    Iord = np.argsort(Lr, kind='stable')             # I-rank -> D-rank
    Irank = np.empty(m, np.int64); Irank[Iord] = np.arange(m)
    G = Irank[succD]                                 # tau: D -> I of successor
    bucketI = Lr[Iord]                               # byte of I-rank slot
    # ---- bands (row-adjacent rule + terminal bucket cut)
    head = np.zeros(n, bool); head[st] = True
    Ht = head[isa].astype(np.int64)
    CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    a0 = np.arange(m - 1)
    hc = CH[tR[1:] + w[1:]] - CH[tR[1:] + 1]
    same = (rowsR[1:] == rowsR[:-1] + 1) & (w[:-1] == w[1:]) & (hc == 0) & \
           (bucketI[G[:-1]] == bucketI[G[1:]])
    assert np.all(G[1:][same] == G[:-1][same] + 1)
    bst = np.concatenate(([True], ~same))
    bid = np.cumsum(bst) - 1
    nb = int(bst.sum())
    d0 = np.flatnonzero(bst)                         # band start D-rank
    h = np.diff(np.append(d0, m))                    # band height (rows)
    isucc = G[d0]
    bw = w[d0]
    bc = bucketI[isucc]
    lit = bw == 1
    out = dict(block=i, n=int(n), m=int(m), r=int(len(st)), bands=nb,
               bands_open=int(COSTS[i]['bands']), m_open=int(COSTS[i]['m']),
               bands_lit=int(lit.sum()), bands_short=int(((bw > 1) & (bw <= 16)).sum()),
               bands_long=int((bw > 16).sum()),
               bands_short_open=int(COSTS[i]['bands_short']), bands_long_open=int(COSTS[i]['bands_long']))
    # ---- 1b law: links[G^-1(I(x))] = D(x) for every x  <=>  G^-1(Irank[d]) = pred(d)
    Ginv = np.empty(m, np.int64); Ginv[G] = np.arange(m)
    predD = np.empty(m, np.int64); predD[succD] = np.arange(m)
    out['law_ok'] = bool(np.all(Ginv[Irank] == predD))
    # inside-band translation of G^-1: Ginv[isucc_b + k] = d0_b + k
    ib = np.argsort(isucc, kind='stable')            # bands in I order (bucket order, then I)
    s_is, s_d0, s_h, s_c, s_lit = isucc[ib], d0[ib], h[ib], bc[ib], lit[ib]
    assert np.all(np.diff(s_is) == s_h[:-1])         # bands tile the I axis
    rowI_band = np.repeat(np.arange(nb), s_h)        # band (I order index) per I-rank
    out['band_translation_ok'] = bool(np.all(Ginv == np.repeat(s_d0, s_h) + (np.arange(m) - np.repeat(s_is, s_h))))
    # ---- transitions within bucket (I order)
    samec = s_c[1:] == s_c[:-1]
    contig = samec & (s_d0[1:] == s_d0[:-1] + s_h[:-1])
    contig_lit = contig & s_lit[1:] & s_lit[:-1]
    nbk = int(len(np.unique(s_c)))
    out['buckets_nonempty'] = nbk
    out['transitions'] = int(samec.sum())            # = bands - buckets
    out['transitions_contig'] = int(contig.sum())
    out['transitions_contig_lit'] = int(contig_lit.sum())
    run_start = np.concatenate(([True], ~contig))
    nruns = int(run_start.sum())
    out['band_runs'] = nruns
    rid = np.cumsum(run_start) - 1
    run_rows = np.bincount(rid, weights=s_h, minlength=nruns).astype(np.int64)
    run_c = s_c[run_start]
    out['band_runs_per_byte'] = np.bincount(run_c, minlength=256).astype(int).tolist()
    out['bands_per_byte'] = np.bincount(s_c, minlength=256).astype(int).tolist()
    # ---- thin entries in L (row) order: thin runs, plus the primary if it splits a thick run
    thin = ln <= limit
    es = st[thin].astype(np.int64); ew = ln[thin].astype(np.int64)
    if not R[p] or (ln[np.searchsorted(st, p, side='right') - 1] > limit):
        es = np.append(es, p); ew = np.append(ew, 1)
        o = np.argsort(es, kind='stable'); es, ew = es[o], ew[o]
    Dstart = np.searchsorted(rowsR, es)              # D-rank of first row
    assert np.all(rowsR[Dstart] == es)
    I0 = Irank[Dstart]
    assert np.all(Irank[Dstart + ew - 1] == I0 + ew - 1)   # a thin entry is I-consecutive
    ne = len(es)
    out['thin_entries'] = int(ne); out['thin_runs'] = int(thin.sum()); out['records_open'] = int(COSTS[i]['mtf_runs'])
    # straddles: band starts strictly inside (I0, I0+ew)
    k1 = np.searchsorted(s_is, I0, side='right'); k2 = np.searchsorted(s_is, I0 + ew, side='left')
    strad = k2 - k1
    out['straddles'] = int(strad.sum())
    out['entries_straddling'] = int((strad > 0).sum())
    # segments: split each entry at interior band starts
    nseg = 1 + strad
    segE = np.repeat(np.arange(ne), nseg)
    segk = np.repeat(k1 - 1, nseg) + (np.arange(int(nseg.sum())) - np.repeat(np.cumsum(nseg) - nseg, nseg))
    segk = np.maximum(segk, np.repeat(k1 - 1, nseg))
    # segment I-start = max(I0, band start), end = min(I0+ew, band end)
    bs_I = s_is[segk]; be_I = s_is[segk] + s_h[segk]
    sI0 = np.maximum(I0[segE], bs_I); sI1 = np.minimum(I0[segE] + ew[segE], be_I)
    slen = sI1 - sI0
    assert np.all(slen > 0)
    off = sI0 - bs_I
    out['segments'] = int(len(slen))
    out['seg_rows'] = int(slen.sum())
    rem = s_h[segk] - off                            # positions left in the band at the segment start
    out['seg_blind16_safe'] = int((rem >= 16).sum())
    out['seg_blind8_safe'] = int(((rem >= 8) & (slen <= 8)).sum())
    out['seg_band_final'] = int((off + slen == s_h[segk]).sum())
    # thin entries per band run
    run_of_seg = rid[segk]
    seg_per_run = np.bincount(run_of_seg, minlength=nruns)
    out['seg_per_band_run_hist'] = np.bincount(np.minimum(seg_per_run, 64), minlength=65).astype(int).tolist()
    out['band_run_rows_q'] = [int(x) for x in np.percentile(run_rows, [10, 50, 90, 99])]
    out['band_run_rows_mean'] = float(run_rows.mean())
    out['band_rows_q'] = [int(x) for x in np.percentile(s_h, [10, 50, 90, 99])]
    out['seg_rows_mean'] = float(slen.mean())
    # band runs per byte: summary
    rpb = np.bincount(run_c, minlength=256)
    out['bytes_with_runs'] = int((rpb > 0).sum()); out['max_runs_one_byte'] = int(rpb.max())
    # write targets in D: segment target start = s_d0[segk] + off
    tgt = s_d0[segk] + off
    # 1b order = row order of segments (entries are in L order; segments of one entry are consecutive)
    if sim:
        # Open wiring: bands in (bucket, I) order, link writes dst..dst+h (4 B), plus sequential band-record
        # reads (16 B each) and Q reads (2 B per row, contiguous in I order); separate address spaces.
        OFF_Q = 1 << 40; OFF_BR = 2 << 40; OFF_REC = 3 << 40
        lw_open = seg_lines(s_d0, s_h, 4)
        lw_1b = seg_lines(tgt, slen, 4)
        # interleave auxiliary streams approximately: per band (Open) / per segment (1b)
        q_lines = ((np.arange(m) * 2) >> 6)
        br_lines = ((np.arange(nb) * 16) >> 6)
        # Open sequence: for each band: band record line, Q lines of its rows, link lines
        seqo = []
        lwo = np.array(lw_open); cnt_o = ((s_d0 + s_h) * 4 - 1 >> 6) - ((s_d0 * 4) >> 6) + 1
        po = 0; qpos = 0
        for k in range(nb):
            seqo.append(OFF_BR + int(br_lines[k]))
            q0 = (qpos * 2) >> 6; q1 = ((qpos + int(s_h[k])) * 2 - 1) >> 6
            seqo.extend(range(OFF_Q + q0, OFF_Q + q1 + 1))
            qpos += int(s_h[k])
            c = int(cnt_o[k]); seqo.extend(lw_open[po:po + c]); po += c
        # 1b sequence: record line every 32 records (approx: one record per entry plus thick records),
        # band record line when a segment starts a band, link lines
        seqb = []
        lwb = lw_1b; cnt_b = ((tgt + slen) * 4 - 1 >> 6) - ((tgt * 4) >> 6) + 1
        pb = 0
        recs_per_entry = int(COSTS[i]['mtf_runs']) / ne
        newband = off == 0
        for k in range(len(slen)):
            seqb.append(OFF_REC + int(segE[k] * recs_per_entry * 2) // 64)
            if newband[k]:
                seqb.append(OFF_BR + int(br_lines[segk[k]]))
            c = int(cnt_b[k]); seqb.extend(lwb[pb:pb + c]); pb += c
        out['link_line_touches_open'] = len(lw_open); out['link_line_touches_1b'] = len(lw_1b)
        out['lines_links'] = int((m * 4 + 63) // 64)
        for name, seq in (('open', seqo), ('1b', seqb)):
            out[f'l1miss_{name}'] = lru_misses(seq, 64, 8)
            out[f'l2miss_{name}'] = lru_misses(seq, 1024, 4)
        # link-write misses only
        out['l2miss_linksonly_open'] = lru_misses(lw_open, 1024, 4)
        out['l2miss_linksonly_1b'] = lru_misses(lw_1b, 1024, 4)
        out['l1miss_linksonly_open'] = lru_misses(lw_open, 64, 8)
        out['l1miss_linksonly_1b'] = lru_misses(lw_1b, 64, 8)
    return out


if __name__ == '__main__':
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
