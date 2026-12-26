"""Q1: quotient invariants of the code tape (E0, oracle-derived; analysis only).

Per block: visits m in tour order; content word ids (exact, by byte comparison via unique on padded bytes);
maximal bands (census/bands.py definition); order-k determinism of next content word / next band.
Usage: python3 q1.py ID [ID...]   (x1 TRAIN ids only)
"""
import sys, json
import numpy as np
HERE = __file__.rsplit("/", 1)[0]
ROOT = HERE.rsplit("/waves/", 1)[0]
sys.path.insert(0, ROOT + "/tools"); sys.path.insert(0, ROOT + "/census")
import blocks as B
import bands as BD


def word_ids(b, t, lens):
    """exact content ids of return words T[t..t+len) (cyclic), via hashing + verification by length buckets"""
    n = b.n
    T = b.T
    mx = int(lens.max())
    TT = np.concatenate([T, T[:mx + 1]])
    m = len(t)
    # two independent 64-bit polynomial hashes
    h1 = np.zeros(m, np.uint64); h2 = np.zeros(m, np.uint64)
    P1 = np.uint64(1099511628211); P2 = np.uint64(0x9E3779B97F4A7C15 | 1)
    for k in range(mx):
        live = np.flatnonzero(lens > k)
        if len(live) == 0:
            break
        v = TT[t[live] + k].astype(np.uint64) + np.uint64(1)
        h1[live] = h1[live] * P1 + v
        h2[live] = h2[live] * P2 + (v ^ np.uint64(0x5bd1e995))
    key = np.stack([h1, h2, lens.astype(np.uint64)], 1)
    _, ids = np.unique(key, axis=0, return_inverse=True)
    return ids.ravel()


def one(i):
    b = B.load(i, "x1")
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows)
    n = b.n
    wid = word_ids(b, t, lens)
    # maximal band id per retained rank, then per visit
    srt, nxt, wst, wl = BD.first_return(b, mask)
    # same-band continuation (as in bands.bands), using content ids
    rank = np.full(n, -1, np.int64); rank[srt] = np.arange(m)
    r_of = rank[rows]                      # R-rank of each visit (tour order)
    wid_r = np.empty(m, np.int64); wid_r[r_of] = wid
    cont = np.zeros(m, bool)
    cont[1:] = (wid_r[1:] == wid_r[:-1]) & (nxt[1:] == nxt[:-1] + 1)
    band_r = np.cumsum(~cont) - 1
    band = band_r[r_of]                    # band per visit in tour order
    Bn = int(band_r.max()) + 1
    lit = lens == 1
    out = dict(id=i, n=n, m=m, words=int(wid.max()) + 1, bands=Bn, lit=int(lit.sum()))
    # order-k determinism over the cyclic sequence (text order)
    for name, seq in (("w", wid), ("b", band)):
        s = seq.astype(np.int64)
        K = int(s.max()) + 1
        nx = np.roll(s, -1)
        for k in (1, 2, 3, 4):
            # context = last k symbols ending at t
            ctx = np.zeros(m, np.int64)
            ok = True
            # hash contexts exactly via unique on stacked columns
            cols = [np.roll(s, j) for j in range(k)]
            C = np.stack(cols, 1)
            _, cid = np.unique(C, axis=0, return_inverse=True)
            cid = cid.ravel()
            pair = cid * (K + 1) + nx
            up = np.unique(pair)
            nsucc = np.bincount(up // (K + 1), minlength=int(cid.max()) + 1)
            det = nsucc[cid] == 1
            out[f"{name}_ctx{k}"] = int(cid.max()) + 1
            out[f"{name}_edges{k}"] = len(up)
            out[f"{name}_det{k}"] = int(det.sum())
    # band-level fanout weighted by visits: number of distinct successor bands per band
    bs = band; bn = np.roll(band, -1)
    up = np.unique(bs * Bn + bn)
    fan = np.bincount(up // Bn, minlength=Bn)
    out["b_fan1_bands"] = int((fan == 1).sum())
    out["b_fan1_visits"] = int((fan[bs] == 1).sum())
    out["b_fan_mean_vis"] = float(fan[bs].mean())
    # literal-visit split of determinism
    return out


if __name__ == "__main__":
    for i in map(int, sys.argv[1:]):
        print(json.dumps(one(i)), flush=True)
