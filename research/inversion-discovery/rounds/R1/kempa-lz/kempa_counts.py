"""kempa-lz: data-dependent quantities of Kempa SODA 2019 (arXiv:1712.04886v8) on the captured blocks.

ANALYSIS ONLY. sa, lcp, T, isa are oracles; every count below is a property of the block that a Kempa-style
decoder would have to PAY to acquire (it is not an input). Build-free, numpy.

Per block:
  K_tau   = |R_tau| = #{i : LCS[i] < tau}  (Kempa s3.3 tau-runs; LCS = common LEFT context of rows i-1, i;
            Lemma 3.4: LCS[i] = 0 at a run head, else LCS[LF i] + 1).  = labelled pieces of LF^tau.
  KT_tau  = translation-only pieces of LF^tau (#{i : LF^tau(i) != LF^tau(i-1) + 1} + 1).
  Qsum_tau= sum_{j<tau-1} |Q_j| = Psi queries of Kempa's own R_tau construction (Q_j = {LCS = j}).
  d_k     = #{x : lcp[x] < k}: F-side (right-context) k-mer classes (sync-set membership / LCE names).
  LZ77 / lex-parse phrase starts: residual walk lengths to the nearest text sample (multiples of tau).
  run heads: SA-query walk lengths Delta = sa[h] mod tau (Kempa s5.1 SA query, s6.2 list Q).
  s7.3: per-row h(x) = min{k >= 0 : LF^k(x) is a run head}; block LF-distance = min over the block.
  sync sets (Kempa-Kociumaka STOC 2019 definition, random tau-mer IDs, periodic tau-mers excluded): |S|.

usage: python3 -B kempa_counts.py OUT.json [block ids...]
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402  (read-only reuse: lpf, greedy, lex_parse, sparse_table)

TAUS = [1, 2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24, 32, 48, 64, 96, 128]
KS = [1, 2, 4, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192]
RES_TAUS = [2, 4, 8, 16, 32, 64]
BETAS = [4, 8, 16, 32, 64]
SYNC_TAUS = [4, 8, 16, 32]


def lcs_left(b):
    """LCS[i] (common left context of rows i-1, i; LCS[0] = 0) by pointer doubling along LF."""
    n = b.n
    L = b.L
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    lf = b.lf()
    d = (~head).astype(np.int64)
    ptr = np.where(head, np.arange(n, dtype=np.int64), lf)
    for _ in range(21):  # 2^21 > 900,000
        d = d + d[ptr]
        ptr = ptr[ptr]
    return head, np.minimum(d, n)


def verify_lcs(b, lcs, k=3000, cap=4000, seed=1):
    rng = np.random.default_rng(seed)
    T = b.T
    n = b.n
    sa = b.sa.astype(np.int64)
    bad = 0
    for i in rng.integers(1, n, k):
        a, c = sa[i], sa[i - 1]
        m = 0
        while m < cap and T[(a - 1 - m) % n] == T[(c - 1 - m) % n]:
            m += 1
        if min(m, cap) != min(int(lcs[i]), cap):
            bad += 1
    return bad


def window_min(a, w):
    """min over a[i .. i+w-1] for i in [0, len(a)-w]"""
    lv = ct.sparse_table(a)
    j = int(np.floor(np.log2(w)))
    tab = lv[j]
    m = len(a) - w + 1
    return np.minimum(tab[:m], tab[w - (1 << j): w - (1 << j) + m])


def sync_set_size(b, tau, isa, seed=7):
    """Kempa-Kociumaka synchronising set: i in S iff min{id(j): j in [i, i+tau], j not periodic}
    is attained at i or i+tau. id = random permutation of tau-mer classes (lcp < tau boundaries)."""
    n = b.n
    T = b.T
    lcp = b.lcp
    cls = np.cumsum(lcp < tau) - 1  # class of row (first tau bytes of the rotation), cyclic
    rng = np.random.default_rng(seed)
    perm = rng.permutation(int(cls[-1]) + 1).astype(np.int64)
    ident = perm[cls[isa]]  # by text position (cyclic rotation's first tau bytes)
    # periodic tau-mers: smallest period <= tau // 3 (text-linear windows; rotation wrap ignored, tiny)
    per = np.zeros(n, bool)
    for q in range(1, tau // 3 + 1):
        eq = np.zeros(n, np.int64)
        eq[: n - q] = T[: n - q] == T[q:]
        cs = np.concatenate(([0], np.cumsum(eq)))
        w = tau - q
        j = np.arange(n - tau + 1)
        per[: n - tau + 1] |= (cs[j + w] - cs[j]) == w
    BIG = np.int64(1 << 62)
    idv = np.where(per, BIG, ident)
    m = window_min(idv, tau + 1)  # m[i] = min over [i, i+tau]
    i = np.arange(len(m))
    ok = (m < BIG) & ((m == idv[i]) | (m == idv[i + tau]))
    ok = ok[: max(0, n - 2 * tau + 1)]
    return int(ok.sum()), int(per.sum())


def block_stats(i):
    t0 = time.time()
    b = B.load(i)
    n = b.n
    out = dict(id=i, n=n, p=int(b.p))
    st, ln, by = b.runs()
    r = len(st)
    out["r"] = r
    out["m_open"] = int(b.open_retained().sum())
    head, lcs = lcs_left(b)
    out["lcs_verify_bad"] = verify_lcs(b, lcs)
    out["lcs_max"] = int(lcs.max())
    # K_tau, Kempa's own construction count (sum_{j <= tau-2} |Q_j|)
    hist = np.bincount(np.minimum(lcs, 4096), minlength=4097)
    cum = np.cumsum(hist)
    out["K"] = {t: int(cum[t - 1]) for t in TAUS}
    out["Qsum"] = {t: int(cum[t - 2]) if t >= 2 else 0 for t in TAUS}
    # translation-only pieces of LF^tau
    lf = b.lf()
    cur = np.arange(n, dtype=np.int64)
    KT = {}
    tt = 0
    for t in TAUS:
        while tt < t:
            cur = lf[cur]
            tt += 1
        KT[t] = int(1 + np.count_nonzero(cur[1:] != cur[:-1] + 1))
    out["KT"] = KT
    # F-side k-mer classes
    lcp = b.lcp.astype(np.int64)
    out["d"] = {k: int(np.count_nonzero(lcp < k)) for k in KS}
    # LZ77 (exact linear, census-text ct.lpf) and lex-parse phrase starts
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    zst, zln = ct.greedy(LPF)
    isa = b.isa()
    vst, vln = ct.lex_parse(b.sa, b.lcp, isa)
    out["z"] = int(len(zst))
    out["v"] = int(len(vst))
    sa = b.sa.astype(np.int64)
    res = {}
    for t in RES_TAUS:
        zs = zst[1:]
        vs = vst[1:]
        heads = np.flatnonzero(head)
        # forward residual (Psi steps from sample floor(j/t)t) and backward (LF steps from ceil(j/t)t)
        res[t] = dict(
            lz_fwd=int((zs % t).sum()), lz_bwd=int(((-zs) % t).sum()),
            lex_fwd=int((vs % t).sum()), lex_bwd=int(((-vs) % t).sum()),
            # SA query at the lex source row isa[j]-1: Delta = sa[row] mod t LF steps
            lex_src_sa=int((sa[isa[vs] - 1] % t).sum()),
            # SA queries at run heads (Kempa s6.2 list Q / r-index toehold samples)
            head_sa=int((sa[heads] % t).sum()),
        )
    out["res"] = res
    # Kempa s7.3: h(x) = min{k >= 0: LF^k(x) is a run head}; via text positions
    Ht = head[isa]  # Ht[j]: row of text position j is a run head
    pos = np.where(Ht, np.arange(n), -1)
    last = np.maximum.accumulate(pos)
    if not Ht[0]:
        # cyclic wrap: positions before the first marked one count back from the last marked one
        lastmark = int(np.flatnonzero(Ht)[-1])
        firstpart = last < 0
        last = np.where(firstpart, lastmark - n, last)
    h_text = np.arange(n) - last
    h_row = h_text[sa]
    out["h_mean"] = float(h_row.mean())
    bd = {}
    for beta in BETAS:
        nb = n // beta
        mins = h_row[: nb * beta].reshape(nb, beta).min(axis=1)
        bd[beta] = dict(blocks=int(nb), sum_dist=int(mins.sum()), zero=int((mins == 0).sum()),
                        mean=float(mins.mean()), p90=float(np.percentile(mins, 90)))
        # rows within beta-1 of a run head (union of the r*beta windows crossing a run boundary)
        near = np.zeros(n + beta, np.int64)
        hs = np.flatnonzero(head)
        np.add.at(near, np.maximum(hs - (beta - 1), 0), 1)
        np.add.at(near, np.minimum(hs + beta, n), -1)
        bd[beta]["rows_near_heads"] = int(np.count_nonzero(np.cumsum(near[:n]) > 0))
    out["blockdist"] = bd
    # synchronising sets
    sy = {}
    for t in SYNC_TAUS:
        s, per = sync_set_size(b, t, isa)
        sy[t] = dict(S=s, periodic_positions=per, d_2tau=int(np.count_nonzero(lcp < 2 * t)),
                     d_3tau=int(np.count_nonzero(lcp < 3 * t)))
    out["sync"] = sy
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    dst = sys.argv[1]
    ids = [int(x) for x in sys.argv[2:]]
    res = []
    for i in ids:
        o = block_stats(i)
        res.append(o)
        print(json.dumps(dict(id=o["id"], n=o["n"], r=o["r"], z=o["z"], v=o["v"], K16=o["K"][16],
                              K32=o["K"][32], lcs_bad=o["lcs_verify_bad"], secs=o["secs"])), flush=True)
        with open(dst, "w") as f:
            json.dump(res, f, indent=1)
