"""Follow-up to p1count.py: worst cases of the row directory dir[z >> b] over P8's F-piece table, band-start (j = 0)
lookups, and the capacity bound for emitting the F-piece table per byte inside Pass 1 (one sweep, C from MTF counts).
F-pieces are built from Pass 1 outputs exactly as in p1count.py (verified there against the lf oracle).
Oracle (counting only): sa/isa for band-start paths (principal scan_len.py method).
Usage: python3 dirscan.py ID [ID ...] (<= 8) -> JSON lines."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

LIMIT = 16


def run(i):
    b = B.load(i); n, p, L = b.n, b.p, b.L
    st, ln, ch = b.runs(); st = st.astype(np.int64); ln = ln.astype(np.int64); ch = ch.astype(np.int64)
    thin = ln <= LIMIT
    tpos, tw, tc = st[~thin], ln[~thin], ch[~thin]
    k = int(np.searchsorted(st, p, 'right') - 1)
    if ln[k] > LIMIT:
        j = int(np.searchsorted(tpos, st[k])); ps, pw = [], []
        if p > st[k]: ps.append(st[k]); pw.append(p - st[k])
        if p + 1 < st[k] + ln[k]: ps.append(p + 1); pw.append(st[k] + ln[k] - p - 1)
        tpos = np.concatenate((tpos[:j], np.array(ps, np.int64), tpos[j + 1:]))
        tw = np.concatenate((tw[:j], np.array(pw, np.int64), tw[j + 1:]))
        tc = np.concatenate((tc[:j], np.full(len(ps), ch[k], np.int64), tc[j + 1:]))
    ns = len(tpos)
    R = b.open_retained(LIMIT); Rrows = np.flatnonzero(R).astype(np.int64); m = len(Rrows)
    thin_cnt = np.bincount(L[Rrows], minlength=256).astype(np.int64)
    base = np.concatenate(([0], np.cumsum(thin_cnt)))[:256]
    cnt = np.bincount(L, minlength=256).astype(np.int64)
    C = np.concatenate(([0], np.cumsum(cnt)))
    keyR = np.sort(L[Rrows].astype(np.int64) * n + Rrows)
    tb = np.searchsorted(keyR, tc * n + tpos) - base[tc]
    oF = np.argsort(tc, kind='stable'); tw_o, tc_o = tw[oF], tc[oF]
    cs = np.cumsum(tw_o) - tw_o; g0 = np.searchsorted(tc_o, tc_o, 'left')
    TR = np.empty(ns, np.int64); TR[oF] = cs - cs[g0]
    f = C[tc] + tb + TR
    nonempty = np.flatnonzero(C[1:] > C[:-1])
    BF = np.unique(np.concatenate((C[nonempty], f, f + tw))); BF = BF[BF < n]
    isb = np.zeros(n, bool); isb[BF] = True
    pidx = np.cumsum(isb) - 1
    o = dict(block=i, n=int(n), strips=int(ns), fpieces=int(len(BF)))
    # per-byte F-piece count vs the one-sweep capacity bound 2*floor(counts[c]/17) + 1 (strips of c <= counts[c]/17)
    cb = np.searchsorted(C, BF, 'right') - 1
    per = np.bincount(cb, minlength=256)
    bound = 2 * (cnt // (LIMIT + 1)) + 1
    o['onesweep_bound_ok'] = bool((per <= bound).all())
    o['onesweep_bound_entries'] = int(bound[cnt > 0].sum())
    # piece boundaries per directory cell (worst case)
    for bits in (5, 6):
        cells = (n + (1 << bits) - 1) >> bits
        per_cell = np.add.reduceat(isb.astype(np.int64), np.arange(cells) << bits)
        o[f'dir{bits}_max_boundaries_in_cell'] = int(per_cell.max())
        o[f'dir{bits}_cells_ge4_boundaries'] = int((per_cell >= 4).sum())
    # band-start paths (maximal G-bands; principal's definition)
    sa = b.sa.astype(np.int64); isa = b.isa()
    tR = sa[Rrows]; pos_ = np.sort(tR)
    kk = np.searchsorted(pos_, tR, side='right')
    nxt = np.where(kk < m, pos_[np.minimum(kk, m - 1)], pos_[0] + n); w = nxt - tR
    head = np.zeros(n, bool); head[st] = True
    Ht = head[isa].astype(np.int64); CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    F = np.sort(L, kind='stable')
    a, a2 = Rrows[:-1], Rrows[1:]
    same = (a2 == a + 1) & (w[:-1] == w[1:]) & ((CH[tR[1:] + w[1:]] - CH[tR[1:] + 1]) == 0) & (F[a] == F[a2])
    bst = np.concatenate(([True], ~same))
    t0 = tR[bst]; ws = w[bst]; tot = int((ws - 1).sum())
    rep = np.repeat(np.arange(len(ws)), ws - 1)
    off = np.arange(tot) - np.repeat(np.cumsum(ws - 1) - (ws - 1), ws - 1) + 1
    z = isa[(t0[rep] + off) % n]
    xb = Rrows[bst]                                    # band starts (j = 0 lookups)
    for bits in (5, 6):
        for nm, q in (('step', z), ('start', xb)):
            sc = pidx[q] - pidx[(q >> bits) << bits]
            o[f'dir{bits}_{nm}_scan_max'] = int(sc.max())
            o[f'dir{bits}_{nm}_scan_le3'] = float((sc <= 3).mean())
            o[f'dir{bits}_{nm}_scan_mean'] = float(sc.mean())
    o['steps'] = tot; o['band_starts'] = int(len(xb))
    return o


if __name__ == '__main__':
    ids = [int(a) for a in sys.argv[1:]]; assert len(ids) <= 8
    for i in ids:
        print(json.dumps(run(i)), flush=True)
