#!/usr/bin/env python3
"""R6 check of completeness-audit: independent recount on fresh blocks (ANALYSIS ONLY; sa, lcp, T are oracles).

Per block:
  r, n, m; z (exact greedy LZ77 via map/census-text ct.lpf + ct.greedy, as OPL/R4) and its OPL K_class histogram
     (most-recent source, census.most_recent_source) -> LZ copy-loop reference on the SAME blocks.
  CDAWG e by an independent stack traversal of the LCP intervals (not the inventor's psv/nsv grouping).
  Recompression RLSLP by an independent implementation (own RNG/partition rules: rand1 = one random partition per
     round, best8 = best of 8 random partitions, both directions), with:
     - a rules-only top-down EXPANSION check against T (every block, every variant),
     - the memoised first-expansion decoder simulated exactly (top-down, leftmost occurrence = first expansion):
       copy ops (len, dist), literal stores, rule first-expansions; coverage check sum(len)+lits == n and a
       byte-exact check of sampled copies; merged parse P' (adjacent copies with equal distance merged).
Usage: recount.py ID ... > recount.jsonl
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/oracle-price-list")
import blocks as B  # noqa: E402
import ct  # noqa: E402
import census as C  # noqa: E402  (most_recent_source, hist_lc_dc: OPL's own K_class histogram)


def cdawg_stack(L, lcp):
    n = len(L)
    a = lcp.astype(np.int64).tolist()
    a[0] = 0
    head = np.zeros(n, np.int64)
    head[1:] = (L[1:] != L[:-1])
    rbc = np.cumsum(head).tolist()
    sl, sb, sc = [0], [0], [0]
    e = nodes = ints = 0

    def rep(ell, lb, rb, c):
        nonlocal e, nodes, ints
        ints += 1
        if rbc[rb] - rbc[lb] > 0:
            nodes += 1
            e += c + 1

    for i in range(1, n):
        l = a[i]
        lb = i - 1
        while l < sl[-1]:
            ell, lb0, c = sl.pop(), sb.pop(), sc.pop()
            rep(ell, lb0, i - 1, c)
            lb = lb0
        if l > sl[-1]:
            sl.append(l); sb.append(lb); sc.append(1)
        else:
            sc[-1] += 1
    while sl:
        ell, lb0, c = sl.pop(), sb.pop(), sc.pop()
        rep(ell, lb0, n - 1, c)
    return dict(e=e, mr_nodes=nodes, intervals=ints)


def recompress(T, rule, seed):
    """returns g, rounds, sub-round records (top-down data), rule tables"""
    rng = np.random.default_rng(1000 + seed)
    n = len(T)
    s = T.astype(np.int64)
    sp = np.arange(n, dtype=np.int64)
    nxt = 256
    kind, ra, rb = [], [], []          # per new symbol (id - 256): 0 pair / 1 block; a; b or k
    subs = []
    rounds = 0
    while len(s) > 1:
        rounds += 1
        h = np.ones(len(s), bool)
        h[1:] = s[1:] != s[:-1]
        st = np.flatnonzero(h)
        ln = np.diff(np.append(st, len(s)))
        if (ln > 1).any():
            sym = s[st].copy()
            mk = ln > 1
            keys = sym[mk] * (1 << 21) + ln[mk]
            u, inv = np.unique(keys, return_inverse=True)
            kind.append(np.ones(len(u), np.int8)); ra.append(u >> 21); rb.append(u & ((1 << 21) - 1))
            lo = nxt
            sym[mk] = nxt + inv
            nxt += len(u)
            subs.append(dict(kind="B", lo=lo, hi=nxt, s_out=sym.astype(np.int32), sp_out=sp[st].astype(np.int32), cov=st.astype(np.int32), cnt=ln.astype(np.int32)))
            s, sp = sym, sp[st]
        if len(s) <= 1:
            break
        trials = 1 if rule == "rand1" else 8
        best = None
        for _ in range(trials):
            side = rng.integers(0, 2, size=nxt, dtype=np.int8)
            x, y = side[s[:-1]], side[s[1:]]
            for d in (0, 1):
                isp = (x == d) & (y == 1 - d)
                c = int(isp.sum())
                if best is None or c > best[0]:
                    best = (c, isp)
        pos = np.flatnonzero(best[1])
        if len(pos) == 0:
            continue
        keys = s[pos] * nxt + s[pos + 1]
        u, inv = np.unique(keys, return_inverse=True)
        kind.append(np.zeros(len(u), np.int8)); ra.append(u // nxt); rb.append(u % nxt)
        lo = nxt
        s2 = s.copy()
        s2[pos] = nxt + inv
        nxt += len(u)
        keep = np.ones(len(s), bool)
        keep[pos + 1] = False
        cov = np.flatnonzero(keep)
        isfirst = np.zeros(len(s), bool)
        isfirst[pos] = True
        subs.append(dict(kind="P", lo=lo, hi=nxt, s_out=s2[keep].astype(np.int32), sp_out=sp[keep].astype(np.int32), cov=cov.astype(np.int32),
                         cnt=(1 + isfirst[keep]).astype(np.int32)))
        s, sp = s2[keep], sp[keep]
    K = np.concatenate(kind) if kind else np.zeros(0, np.int8)
    A = np.concatenate(ra) if ra else np.zeros(0, np.int64)
    Bb = np.concatenate(rb) if rb else np.zeros(0, np.int64)
    return nxt - 256, rounds, subs, (K, A, Bb), s


def expand_check(T, subs, rules, top):
    """rules-only top-down expansion of the final sequence; returns True iff it equals T"""
    K, A, Bb = rules
    seq = top.copy()
    for sr in reversed(subs):
        lo, hi = sr["lo"], sr["hi"]
        new = (seq >= lo) & (seq < hi)
        idx = np.where(new, seq - 256, 0)
        isblk = new & (K[idx] == 1)
        ispair = new & (K[idx] == 0)
        cnt = np.where(isblk, Bb[idx], np.where(ispair, 2, 1))
        base = np.where(new, A[idx], seq)
        out = np.repeat(base, cnt)
        off = np.concatenate(([0], np.cumsum(cnt)[:-1]))
        out[off[ispair] + 1] = Bb[idx[ispair]]
        seq = out
    return len(seq) == len(T) and bool((seq == T).all())


def memo_decoder(T, subs):
    """exact simulation of the memoised first-expansion decoder: copy ops, literals, first expansions"""
    n = len(T)
    act = np.ones(1, bool)
    cps_st, cps_ln, cps_d, cps_sym = [], [], [], []
    occ_sym, occ_st = [], []
    first_exp = 0
    for sr in reversed(subs):
        so, spo, cov, cnt = sr["s_out"], sr["sp_out"], sr["cov"], sr["cnt"]
        lo, hi = sr["lo"], sr["hi"]
        lenout = np.diff(np.append(spo, n))
        new = (so >= lo) & (so < hi)
        an = np.flatnonzero(act & new)
        firstm = np.zeros(len(so), bool)
        if len(an):
            u, fi = np.unique(so[an], return_index=True)
            firstm[an[fi]] = True
            first_exp += len(u)
            fpos = np.zeros(hi - lo, np.int64)
            fpos[u - lo] = spo[an[fi]]
            nf = an[~firstm[an]]
            cps_st.append(spo[nf]); cps_ln.append(lenout[nf]); cps_d.append(spo[nf] - fpos[so[nf] - lo])
            cps_sym.append(so[nf].astype(np.int64))
            occ_sym.append(so[an].astype(np.int64)); occ_st.append(spo[an].astype(np.int64))
        # children activity
        nin = int(cov[-1] + cnt[-1])
        act_in = np.zeros(nin, bool)
        pas = act & ~new                      # unchanged symbols pass down
        act_in[cov[pas]] = True
        fe = np.flatnonzero(firstm)
        if sr["kind"] == "P":
            act_in[cov[fe]] = True
            act_in[cov[fe] + 1] = True
        else:                                  # block X = A^k: first A active, then one self-overlapping copy
            act_in[cov[fe]] = True
            unit = lenout[fe] // cnt[fe]
            cps_st.append(spo[fe] + unit); cps_ln.append(lenout[fe] - unit); cps_d.append(unit)
            cps_sym.append(np.full(len(fe), -1, np.int64))
        act = act_in
    lits = int(act.sum())
    st = np.concatenate(cps_st).astype(np.int64); ln = np.concatenate(cps_ln).astype(np.int64)
    d = np.concatenate(cps_d).astype(np.int64); sy = np.concatenate(cps_sym)
    o = np.argsort(st, kind="stable")
    st, ln, d, sy = st[o], ln[o], d[o], sy[o]
    # variant: memo table updated at every emitted occurrence -> source = most recent PRUNED-tree occurrence
    osy = np.concatenate(occ_sym); ost = np.concatenate(occ_st)
    oo = np.lexsort((ost, osy))
    osy, ost = osy[oo], ost[oo]
    prev = np.full(len(ost), -1, np.int64)
    same = np.zeros(len(ost), bool)
    same[1:] = osy[1:] == osy[:-1]
    prev[1:][same[1:]] = ost[:-1][same[1:]]
    key_o = osy * (1 << 21) + ost
    nt = sy >= 0
    kq = sy[nt] * (1 << 21) + st[nt]
    j = np.searchsorted(key_o, kq)
    assert (key_o[j] == kq).all()
    d_recent = d.copy()
    d_recent[nt] = st[nt] - prev[j]
    assert (prev[j] >= 0).all()
    cover_ok = int(ln.sum()) + lits == n
    # byte-exact check of sampled copies (forward byte-copy semantics, overlap allowed)
    rng = np.random.default_rng(7)
    smp = rng.choice(len(st), size=min(4000, len(st)), replace=False)
    bad = 0
    for k in smp.tolist():
        s_, l_, d_ = int(st[k]), int(ln[k]), int(d[k])
        q = s_ - d_
        if d_ <= 0 or q < 0:
            bad += 1
            continue
        if l_ <= d_:
            bad += int(not np.array_equal(T[s_:s_ + l_], T[q:q + l_]))
        else:
            bad += int(not np.array_equal(T[s_:s_ + l_], np.resize(T[q:s_], l_)))
    # merged parse: adjacent copies (st_i + ln_i == st_{i+1}) with the same distance are one phrase
    mg = np.ones(len(st), bool)
    mg[1:] = ~((st[:-1] + ln[:-1] == st[1:]) & (d[:-1] == d[1:]))
    gid = np.cumsum(mg) - 1
    mln = np.bincount(gid, weights=ln).astype(np.int64)
    md = d[mg]
    return dict(copies=int(len(st)), lits=lits, first_exp=first_exp, cover_ok=cover_ok, bad_sample=bad,
                run_copies=int((sy < 0).sum()), hist=C.hist_lc_dc(ln, d), hist_recent=C.hist_lc_dc(ln, d_recent), merged=int(mg.sum()), hist_merged=C.hist_lc_dc(mln, md),
                mean_copy_len=float(ln.mean()))


def main():
    for i in map(int, sys.argv[1:]):
        t0 = time.time()
        b = B.load(i)
        n = b.n
        rst, rln, _ = b.runs()
        r = len(rst)
        m = int(b.open_retained().sum())
        out = dict(id=i, n=n, r=r, m=m, max_lcp=int(b.lcp.max()))
        if int(b.lcp.max()) >= n:
            out["periodic"] = True
            print(json.dumps(out), flush=True)
            continue
        # LZ77 + OPL K_class histogram on the same block
        LPF, _, _ = ct.lpf(b.sa, b.lcp)
        st, ln = ct.greedy(LPF)
        lit = LPF[st] == 0
        cp = ~lit
        lv = ct.sparse_table(b.lcp.astype(np.int32))
        qq, _ = C.most_recent_source(b.sa, b.lcp, b.isa(), st[cp], ln[cp], lv)
        del lv, LPF
        out["z"] = int(len(st))
        out["lz_lits"] = int(lit.sum())
        out["lz_hist"] = C.hist_lc_dc(ln[cp], st[cp] - qq)
        # CDAWG (independent stack traversal)
        out["cdawg"] = cdawg_stack(b.L, b.lcp)
        # recompression variants
        T = b.T
        res = {}
        for rule, seed in (("rand1", 0), ("best8", 0), ("best8", 1)):
            g, rounds, subs, rules, top = recompress(T, rule, seed)
            ok = expand_check(T, subs, rules, top)
            rec = dict(g=int(g), rounds=rounds, expand_ok=ok, blocks_rules=int((rules[0] == 1).sum()))
            if rule == "best8" and seed == 0:
                rec["memo"] = memo_decoder(T, subs)
            res[f"{rule}_{seed}"] = rec
            del subs
        out["rc"] = res
        out["sec"] = round(time.time() - t0, 1)
        print(json.dumps(out), flush=True)


if __name__ == "__main__":
    main()
