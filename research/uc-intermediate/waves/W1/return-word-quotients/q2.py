"""Q2: return-word quotient invariants of Open's code tape (E0 exact counts on captures; oracle-derived,
analysis only -- a decoder gets none of this for free).

Per x1 TRAIN block (ord < 117), in text (tour) order t = 0..m-1 of Open's retained rows (LIMIT 16 + primary):
  w_t  = content id of the return word (exact: two 64-bit polynomial hashes + length; coarsest quotient that
         preserves spelling, so determinism measured on it is an UPPER bound for Open's finer codes)
  b_t  = maximal band id (census/bands.py definition: consecutive R-ranks, same word, consecutive queue targets)
  r_t  = R-rank (row order) of the visit
Quotient invariants:
  band quotient  : distinct (b_t, b_t+1) edges; visits whose band has ONE successor band (det1b); reusable
                   determinism rdet = sum over deterministic contexts of (count - 1); H(b'|b) bits/visit
  word quotient  : same for contexts of the last k words, k = 1, 2, 3, 4, 8
  coherent tower : visits in bands whose whole image is one translated R-rank interval inside one band
  pieces         : P1 = pieces of next in R-rank space labelled by word; P2 = pieces of next^2 labelled by
                   (word, next word)
  derived seqs   : return words (as code strings) to the 3 most frequent words and the most frequent LONG word:
                   returns, distinct return words
  twins          : visits whose R-rank neighbour (r +- 1) carries the same word and was visited 1..32 / 1..256
                   visits earlier (lane-local twin)
Usage: python3 q2.py ID [ID...]  -> one JSON line per block
"""
import sys, json
import numpy as np
HERE = __file__.rsplit("/", 1)[0]
ROOT = HERE.rsplit("/waves/", 1)[0]
sys.path.insert(0, ROOT + "/tools"); sys.path.insert(0, ROOT + "/census")
import blocks as B
import bands as BD

np.seterr(over="ignore")
import os
SSET = os.environ.get("SSET", "x1")   # x1 TRAIN (ord < 117) or distinct DEV (ord % 50 == 0) only
P1H = np.uint64(1099511628211)
P2H = np.uint64(0x9E3779B97F4A7C15)


def word_ids(b, t, lens):
    T = b.T
    mx = int(lens.max())
    TT = np.concatenate([T, T[:mx + 1]])
    m = len(t)
    h1 = np.zeros(m, np.uint64); h2 = np.zeros(m, np.uint64)
    for k in range(mx):
        live = np.flatnonzero(lens > k)
        if len(live) == 0:
            break
        v = TT[t[live] + k].astype(np.uint64) + np.uint64(1)
        h1[live] = h1[live] * P1H + v
        h2[live] = h2[live] * P2H + (v ^ np.uint64(0x5bd1e995))
    key = np.stack([h1, h2, lens.astype(np.uint64)], 1)
    _, ids = np.unique(key, axis=0, return_inverse=True)
    return ids.ravel().astype(np.int64)


def ctx_stats(s, k, K):
    """contexts = last k symbols ending at t (linear; t >= k-1), successor = s[t+1]"""
    m = len(s)
    idx = np.arange(k - 1, m - 1)
    if k == 1:
        cid = s[idx]
    else:
        C = np.stack([s[idx - j] for j in range(k)], 1)
        _, cid = np.unique(C, axis=0, return_inverse=True)
        cid = cid.ravel()
    nx = s[idx + 1]
    pair = cid * np.int64(K + 1) + nx
    up, pc = np.unique(pair, return_counts=True)
    ctx_of_pair = up // (K + 1)
    nsucc = np.bincount(ctx_of_pair, minlength=int(cid.max()) + 1)
    ccount = np.bincount(cid, minlength=int(cid.max()) + 1)
    det = nsucc[cid] == 1
    detctx = (nsucc == 1)
    rdet = int((ccount[detctx] - 1).sum())
    # plug-in conditional entropy H(next | ctx), bits per visit
    pcx = ccount[ctx_of_pair]
    H = float(-(pc * np.log2(pc / pcx)).sum() / len(idx))
    return dict(ctx=int(len(ccount)), edges=int(len(up)), det=int(det.sum()), rdet=rdet, H=round(H, 4),
                n=int(len(idx))), det


def code_hash(c):
    m = len(c)
    H = np.zeros(m + 1, np.uint64)
    v = c.astype(np.uint64) + np.uint64(1)
    # prefix hash via sequential cumulative: H[i+1] = H[i]*P + v[i]; do it with powers: H[i] = sum v[j] P^(i-1-j)
    pw = np.ones(m + 1, np.uint64)
    for i in range(1, m + 1):  # cheap enough (m ~ 1e5) in python? use cumulative product instead
        break
    pw = np.cumprod(np.concatenate(([np.uint64(1)], np.full(m, P1H, np.uint64)))).astype(np.uint64)
    # H[i] = P^i * sum_{j<i} v[j] * P^{-(j+1)} is not available mod 2^64 (P odd -> invertible!)
    inv = np.uint64(pow(int(P1H), -1, 1 << 64))
    ipw = np.cumprod(np.concatenate(([np.uint64(1)], np.full(m, inv, np.uint64)))).astype(np.uint64)
    S = np.concatenate(([np.uint64(0)], np.cumsum(v * ipw[1:]).astype(np.uint64)))
    return S, pw, ipw


def substr_hash(S, pw, i, j):
    # hash of c[i:j] = sum_{l=i}^{j-1} v[l] P^{j-1-l} = P^{j} * (S[j] - S[i]) * ... normalised: (S[j]-S[i]) * P^{j}
    return (S[j] - S[i]) * pw[j]


def one(i):
    b = B.load(i, SSET)
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows); n = b.n
    w = word_ids(b, t, lens)
    srt, nxt, wst, wl = BD.first_return(b, mask)
    rank = np.full(n, -1, np.int64); rank[srt] = np.arange(m)
    r = rank[rows]                                   # R-rank per visit (tour order)
    w_r = np.empty(m, np.int64); w_r[r] = w
    cont = np.zeros(m, bool)
    cont[1:] = (w_r[1:] == w_r[:-1]) & (nxt[1:] == nxt[:-1] + 1)
    band_r = np.cumsum(~cont) - 1
    bnd = band_r[r]
    Bn = int(band_r.max()) + 1
    W = int(w.max()) + 1
    lit = lens == 1
    longw = lens > 16
    out = dict(id=i, n=n, m=m, words=W, bands=Bn, lit=int(lit.sum()), long=int(longw.sum()))
    # band quotient, order 1
    st, det = ctx_stats(bnd, 1, Bn)
    out.update({f"b1_{k}": v for k, v in st.items()})
    out["b1_det_lit"] = int((det & lit[:-1]).sum())
    st, det = ctx_stats(bnd, 2, Bn)
    out.update({f"b2_{k}": v for k, v in st.items()})
    # word quotient
    for k in (1, 2, 3, 4, 8):
        st, det = ctx_stats(w, k, W)
        out.update({f"w{k}_{kk}": v for kk, v in st.items()})
        if k <= 2:
            out[f"w{k}_det_lit"] = int((det & lit[k - 1:-1]).sum())
    # next in R-rank space
    nR = np.empty(m, np.int64); nR[r] = np.roll(r, -1)
    n2 = nR[nR]
    wn = w_r[nR]
    brk1 = ~((nR[1:] == nR[:-1] + 1) & (w_r[1:] == w_r[:-1]))
    brk2 = ~((n2[1:] == n2[:-1] + 1) & (w_r[1:] == w_r[:-1]) & (wn[1:] == wn[:-1]))
    out["P1"] = int(brk1.sum()) + 1
    out["P2"] = int(brk2.sum()) + 1
    # coherent towers: band whose every row maps to the next R-rank of the previous row's target, same target band
    tb = band_r[nR]                                  # target band per R-rank
    same_tb = np.ones(m, bool); same_tb[1:] = tb[1:] == tb[:-1]
    transl = np.ones(m, bool); transl[1:] = nR[1:] == nR[:-1] + 1
    inner = ~np.concatenate(([True], ~cont[1:]))      # rows that continue their band (not band start)
    # band is coherent iff all its continuing rows have same target band and translation
    bad = inner & ~(same_tb & transl)
    badb = np.bincount(band_r[bad], minlength=Bn) > 0
    fan1 = np.zeros(Bn, bool)
    # fanout-1 bands (all targets in one band) regardless of translation
    up = np.unique(band_r * Bn + tb)
    fan = np.bincount(up // Bn, minlength=Bn)
    out["fan1_visits"] = int((fan[band_r] == 1).sum())
    out["coh_visits"] = int((~badb[band_r]).sum())
    out["coh_visits_w2"] = int((~badb[band_r] & (np.bincount(band_r, minlength=Bn)[band_r] >= 2)).sum())
    # derived sequences (return words to u as code strings, linear tape)
    S, pw, ipw = code_hash(w)
    cnt = np.bincount(w, minlength=W)
    top = list(np.argsort(-cnt)[:3])
    lw = np.unique(w[longw])
    if len(lw):
        top.append(int(lw[np.argmax(cnt[lw])]))
    ds = []
    for u in top:
        occ = np.flatnonzero(w == u)
        if len(occ) < 3:
            continue
        a, z = occ[:-1], occ[1:]
        hh = substr_hash(S, pw, a, z)
        key = np.stack([hh, (z - a).astype(np.uint64)], 1)
        nd = len(np.unique(key, axis=0))
        ds.append(dict(u=int(u), ulen=int(lens[occ[0]]), returns=int(len(a)), distinct=int(nd),
                       mean_len=round(float((z - a).mean()), 2)))
    out["derived"] = ds
    # distinct k-grams of the code tape
    for k in (8, 32):
        hh = substr_hash(S, pw, np.arange(0, m - k), np.arange(k, m))
        out[f"kgram{k}_distinct"] = int(len(np.unique(hh)))
    # lane-local twins: R-rank neighbour with the same word visited 1..L visits earlier
    tpos = np.empty(m, np.int64); tpos[r] = np.arange(m)
    tt = np.arange(m)
    best = np.full(m, 1 << 40, np.int64)
    for dlt in (-1, 1):
        rn = r + dlt
        ok = (rn >= 0) & (rn < m)
        lag = np.full(m, 1 << 40, np.int64)
        lag[ok] = tt[ok] - tpos[rn[ok]]
        same = np.zeros(m, bool); same[ok] = w_r[rn[ok]] == w[ok]
        lag[~same | (lag <= 0)] = 1 << 40
        best = np.minimum(best, lag)
    out["twin_lit_32"] = int(((best <= 32) & lit).sum())
    out["twin_lit_256"] = int(((best <= 256) & lit).sum())
    out["twin_lit_any"] = int(((best < (1 << 40)) & lit).sum())
    return out


if __name__ == "__main__":
    for i in map(int, sys.argv[1:]):
        print(json.dumps(one(i)), flush=True)
