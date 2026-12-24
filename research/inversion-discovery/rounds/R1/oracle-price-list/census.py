#!/usr/bin/env python3
"""oracle-price-list census (R1): per-block counts that price oracle representations. ANALYSIS ONLY.

sa, lcp, T, isa are oracles here: every count is a property of the text that an oracle would hand to a
consumer for free; the pricing (price.py) charges the consumer and reports what acquisition may cost.

Per block, for three parses of T (all are partitions of T in text order):
  lz77 : greedy LZ77 (census-text ct.lpf/greedy, exact linear), source = MOST RECENT earlier occurrence
         of the phrase (best cache class a free oracle can offer), found by scanning the SA interval;
  lex  : lex-parse (ct.lex_parse), source = sa[isa[s]-1] (row above the phrase-start row);
  phi  : Phi-BMS, T cut at sa[L-run heads], source Phi(s) = sa[isa[s]-1] (verified byte-exact below);
and Open's visits (retained rows, LIMIT 16, plus the primary), it records
  F1 histograms (pure copy decoder: every copy phrase by length class x source-distance class),
  F2 histograms (hybrid on Open: copy only *backward* copy phrases of length >= LAMBDA, chase the rest):
     copied phrases by class, copy groups (maximal runs of consecutive copied phrases = stop/resume pairs),
     skipped visits (visit word [t, t') inside a group), split short (<= 16 B) / long (> 16 B),
  cylinder piece counts P_k of psi^k labelled by the next k bytes, k in KS.
Usage: [OUTFILE=name] python3 census.py ID [ID ...]  -> appends one JSON line per block to out/${OUTFILE:-census}.jsonl
"""
import json, os, sys, time
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/census-text')
import blocks as B  # noqa: E402
import ct  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, 'out')
LAMBDAS = [2, 4, 8, 12, 16, 17, 24, 32, 48, 64, 96, 128, 192, 256, 512, 1024]
KS = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64]
L1, L2 = 32 * 1024, 256 * 1024  # i9-10900K per-core L1d / L2 (prices.md s6): distance classes
LONG_REF = 99.8  # mean bytes of Open's measured long visit (release-prices.json:43)


def len_class(l):
    return np.select([l <= 16, l <= 32, l <= 64], [0, 1, 2], 3)


def dist_class(d):
    return np.select([d <= L1, d <= L2], [0, 1], 2)


def hist_lc_dc(l, d):
    """4 x 3 counts (length class x distance class), plus sum of excess bytes over LONG_REF in class 3"""
    h = np.zeros((4, 3), np.int64)
    np.add.at(h, (len_class(l), dist_class(d)), 1)
    exc = float(np.maximum(l[l > 64] - LONG_REF, 0).sum())
    return h.tolist(), exc


def most_recent_source(sa, lcp, isa, st, ln, lv=None):
    """for each copy phrase (st, ln): max{ sa[j] < st : rows j share >= ln with row isa[st] }"""
    n = len(sa)
    x = isa[st]
    lo, hi = x.copy(), x.copy()
    if lv is None:
        lv = ct.sparse_table(lcp.astype(np.int32))
    for j in reversed(range(len(lv))):
        s = 1 << j
        idx = np.flatnonzero(lo - s >= 0)
        ok = lv[j][lo[idx] - s + 1] >= ln[idx]
        lo[idx[ok]] -= s
        idx = np.flatnonzero(hi + s <= n - 1)
        ok = lv[j][hi[idx] + 1] >= ln[idx]
        hi[idx[ok]] += s
    sa64 = sa.astype(np.int64)
    q = np.empty(len(st), np.int64)
    for i in range(len(st)):
        seg = sa64[lo[i]:hi[i] + 1]
        q[i] = seg[seg < st[i]].max()
    return q, (hi - lo + 1)


def hybrid(st, ln, q, ok, t_ret, wl, n):
    """F2 stats per LAMBDA: copy phrases with ok & ln >= LAMBDA; chase everything else"""
    res = {}
    vend = t_ret + wl
    longv = wl > 16
    for lam in LAMBDAS:
        c = ok & (ln >= lam)
        idx = np.flatnonzero(c)
        if len(idx) == 0:
            res[lam] = dict(z=0)
            continue
        # groups: maximal runs of consecutive copied phrase indices (parse is a partition, so adjacent)
        newg = np.ones(len(idx), bool)
        newg[1:] = idx[1:] != idx[:-1] + 1
        gid = np.cumsum(newg) - 1
        gs = st[idx[newg]]
        ge = np.zeros(gid[-1] + 1, np.int64)
        np.maximum.at(ge, gid, st[idx] + ln[idx])
        g = np.searchsorted(gs, t_ret, side='right') - 1
        inside = (g >= 0)
        gg = np.where(inside, g, 0)
        skip = inside & (t_ret >= gs[gg]) & (vend <= ge[gg])
        h, exc = hist_lc_dc(ln[idx], st[idx] - q[idx])
        res[lam] = dict(z=int(len(idx)), groups=int(len(gs)), bytes=int(ln[idx].sum()), hist=h, long_excess=exc,
                        skip_short=int((skip & ~longv).sum()), skip_long=int((skip & longv).sum()),
                        skip_bytes=int(wl[skip].sum()))
    return res


def parse_block(i):
    t0 = time.time()
    b = B.load(i)
    n, sa, lcp, T = b.n, b.sa, b.lcp, b.T
    isa = b.isa()
    sa64 = sa.astype(np.int64)
    out = dict(id=i, n=n)
    rst, rln, _ = b.runs()
    out['r'] = int(len(rst))
    # ---- Open visits
    mask = b.open_retained()
    rows, t_ret, wl = b.tour(mask)
    out['m'] = int(len(rows))
    out['visits_long'] = int((wl > 16).sum())
    out['visits_inline'] = int(((wl >= 2) & (wl <= 16)).sum())
    out['visits_literal'] = int((wl == 1).sum())
    # ---- LZ77 (exact linear greedy), most-recent source
    LPF, SRC, _ = ct.lpf(sa, lcp)
    st, ln = ct.greedy(LPF)
    lit = LPF[st] == 0
    q = np.full(len(st), -1, np.int64)
    cp = ~lit
    lv = ct.sparse_table(lcp.astype(np.int32))
    qq, isz = most_recent_source(sa, lcp, isa, st[cp], ln[cp], lv)
    q[cp] = qq
    # verify every copy byte-exactly against T (overlap allowed: forward byte copy semantics)
    bad = 0
    for s_, l_, q_ in zip(st[cp][:2000].tolist(), ln[cp][:2000].tolist(), qq[:2000].tolist()):
        if l_ <= s_ - q_:
            bad += int(not np.array_equal(T[s_:s_ + l_], T[q_:q_ + l_]))
        else:  # self-overlap: period s_-q_
            per = s_ - q_
            seg = T[q_:s_]
            rep = np.resize(seg, l_)
            bad += int(not np.array_equal(T[s_:s_ + l_], rep))
    out['lz'] = dict(z=int(len(st)), literals=int(lit.sum()), verify_bad_first2000=bad,
                     census_src_dist_le_recent=int((st[cp] - SRC[st[cp]] >= st[cp] - qq).all()))
    out['lz']['F1'] = dict(zip(('hist', 'long_excess'), hist_lc_dc(ln[cp], st[cp] - qq)))
    out['lz']['F1_census_src'] = dict(zip(('hist', 'long_excess'), hist_lc_dc(ln[cp], st[cp] - SRC[st[cp]])))
    out['lz']['len_ge'] = {str(k): [int((ln >= k).sum()), int(ln[ln >= k].sum())] for k in LAMBDAS}
    out['lz']['F2'] = hybrid(st, ln, q, cp, t_ret, wl, n)
    # ---- lex-parse
    lst, lln = ct.lex_parse(sa, lcp, isa)
    lrow = isa[lst]
    llit = (lrow == 0) | (lcp[lrow] == 0)
    lq = np.where(lrow > 0, sa64[np.maximum(lrow - 1, 0)], -1)
    lback = (~llit) & (lq < lst) & (lq + lln <= n)
    lfwd = (~llit) & ~lback
    out['lex'] = dict(v=int(len(lst)), literals=int(llit.sum()), backward=int(lback.sum()), forward=int(lfwd.sum()),
                      backward_bytes=int(lln[lback].sum()), forward_bytes=int(lln[lfwd].sum()))
    cpl = ~llit
    out['lex']['F1_ignoring_direction'] = dict(zip(('hist', 'long_excess'), hist_lc_dc(lln[cpl], np.abs(lst[cpl] - lq[cpl]))))
    out['lex']['F2'] = hybrid(lst, lln, lq, lback, t_ret, wl, n)
    # ---- Phi-BMS: cut at sa[L-run heads]
    # cut at sa[L-run heads]; plus a cut at text position 0 when the primary row is not a run head (the
    # cyclic phrase that wraps is split there: Phi stays continuous across the split, so this is exact)
    cuts = np.unique(np.append(sa64[rst], 0))
    pst = cuts
    pln = np.diff(np.append(cuts, n))
    prow = isa[pst]
    pq = np.where(prow > 0, sa64[np.maximum(prow - 1, 0)], -1)
    # exactness: T[s+k] == T[(Phi(s)+k) mod n] except where the row is an F-bucket head (explicit symbol)
    C = b.C()
    fhead = np.zeros(n, bool)
    fhead[np.unique(C[np.bincount(b.L, minlength=256)[:256] > 0])] = True
    pos = np.arange(n, dtype=np.int64)
    pidx = np.repeat(np.arange(len(pst)), pln)
    off = pos - pst[pidx]
    srcpos = (pq[pidx] + off) % n
    valid_src = pq[pidx] >= 0
    mism = valid_src & (T[srcpos] != T[pos])
    explicit = fhead[isa[pos]] | ~valid_src
    out['phi'] = dict(phrases=int(len(pst)), extra_cut_at_0=int(len(pst) - len(rst)), mismatches_not_explicit=int((mism & ~explicit).sum()),
                      explicit_positions=int(explicit.sum()))
    plit = (pq < 0) | fhead[prow]
    pback = (~plit) & (pq < pst) & (pq + pln <= n)
    pfwd = (~plit) & ~pback
    out['phi'].update(backward=int(pback.sum()), forward=int(pfwd.sum()), backward_bytes=int(pln[pback].sum()),
                      forward_bytes=int(pln[pfwd].sum()), literal_heads=int(plit.sum()))
    cpp = ~plit
    out['phi']['F1_ignoring_direction'] = dict(zip(('hist', 'long_excess'), hist_lc_dc(pln[cpp], np.abs(pst[cpp] - pq[cpp]))))
    out['phi']['len_ge'] = {str(k): [int((pln >= k).sum()), int(pln[pln >= k].sum())] for k in LAMBDAS}
    out['phi']['F2'] = hybrid(pst, pln, pq, pback, t_ret, wl, n)
    # ---- cylinders: pieces of psi^k labelled by the next k bytes (= pieces of LF^k, #25)
    P = {}
    for k in KS:
        pk = isa[(sa64 + k) % n]
        brk = (lcp[1:] < k) | (pk[1:] != pk[:-1] + 1)
        P[str(k)] = int(1 + brk.sum())
    out['cyl'] = P
    out['secs'] = round(time.time() - t0, 2)
    return out


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, os.environ.get('OUTFILE', 'census') + '.jsonl'), 'a') as f:
        for a in sys.argv[1:]:
            o = parse_block(int(a))
            f.write(json.dumps(o) + '\n')
            f.flush()
            print(o['id'], 'n', o['n'], 'r', o['r'], 'm', o['m'], 'z', o['lz']['z'], 'v', o['lex']['v'],
                  'phi bad', o['phi']['mismatches_not_explicit'], 'lzbad', o['lz']['verify_bad_first2000'],
                  'P1', o['cyl']['1'], 'secs', o['secs'], flush=True)
