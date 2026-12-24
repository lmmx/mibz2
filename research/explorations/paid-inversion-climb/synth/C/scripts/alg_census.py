#!/usr/bin/env python3
"""alg_census.py (feed-w-algebra, climb w): exact counts that price five alternative inversion algebras.

Build-free: Python 3 + numpy on the 16 shared captures (captures/MANIFEST.json); nothing is compiled.
Writes out/alg_census.json (per block and pooled by tag) and the per-piece level-2 arrays
$ALG_SCRATCH/alg_level2_<tag>-b<idx>.npy (default /home/user/scratch/pic/alg-feed-w, outside the
repository). Counts only; prices live in alg_price.py.

Per block:
  cycle      psi is one n-cycle (walk visits every row once and ends at p): the Lyndon/bijective and
             leader families (exhaustive check, all n rows).
  pieces     maximal translation pieces of Psi_S on S in row order (S-rank i -> succ(i)), unlabelled
             and labelled (same return word on both sides of every adjacent pair): the S-adic /
             IET-renormalisation family (map: B_0 = 0.544 m on x1).
  level2     a second induction level built piece by piece: for every labelled piece, removing its
             image rows (contracting src_k -> img_k for every k) is ONE elimination step. Counted per
             piece: rows removed, distinct merged words, their puts amortised over every piece sharing the
             merged word (a lower bound for any selection), merged words that cross 16 B while the
             source word was inline (spelling moves from the inline path to LONG), new bands.
  types      the literal / non-literal visit sequence along the tour (factorisation family): fraction
             non-literal, and the Bayes-optimal mispredict rate of a branch on the next visit's type
             given the previous H types (H = 1, 4, 8, 12): a lower bound for any predictor that only
             sees that history.
  batch      m, bits of a tour position, radix passes (11-bit digits) for sort-based inversion.
  ident      literal streaks along the tour (maximal runs of wlen == 1) and the identifier class
             (streak length 33-64, map definition), hex share of their bytes.
"""
import json
import os
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
# per-piece level-2 arrays are large (3-11 MB a block): kept outside the repository
SCR = Path(os.environ.get("ALG_SCRATCH", "/home/user/scratch/pic/alg-feed-w"))
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from load import blocks, load  # noqa: E402

HEX = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF":
    HEX[ch] = True


def word_ids(text, off, wlen, n):
    tb = text.tobytes()
    d = {}
    wid = np.empty(len(off), np.int64)
    for j, (o, w) in enumerate(zip(off.tolist(), wlen.tolist())):
        key = tb[o:o + w] if o + w <= n else tb[o:] + tb[:o + w - n]
        wid[j] = d.setdefault(key, len(d))
    return wid, len(d)


def bayes_mispredict(t, H):
    """min-error rate of predicting t[j] from t[j-H:j] (binary sequence), in-sample."""
    m = len(t)
    if m <= H:
        return 0.0
    ctx = np.zeros(m - H, np.int64)
    for h in range(H):
        ctx = (ctx << 1) | t[h:m - H + h]
    y = t[H:]
    k = 1 << H
    ones = np.bincount(ctx, weights=y, minlength=k)
    tot = np.bincount(ctx, minlength=k)
    return float(np.minimum(ones, tot - ones).sum() / len(y))


def census(b):
    B = load(b)
    n, p = B.n, B.p
    walk = np.asarray(B.walk, np.int64)
    S = np.asarray(B.S, np.int64)
    wlen = np.asarray(B.wlen, np.int64)
    off = np.asarray(B.off, np.int64)
    thin = np.asarray(B.thin)
    text = np.asarray(B.text)
    m = len(S)
    r = {"tag": b[0], "idx": b[1], "n": n, "m": m, "strips": int(len(B.strips))}

    # cycle: one n-cycle (exhaustive)
    seen = np.zeros(n, bool)
    seen[walk] = True
    r["one_cycle"] = bool(seen.all() and int(walk[-1]) == p)
    r["p_thin"] = bool(thin[p])

    # Psi_S in S-rank order
    rows = np.flatnonzero(thin)
    assert len(rows) == m
    rk = np.full(n, -1, np.int64)
    rk[rows] = np.arange(m)
    sr = rk[S]                                  # S-rank of tour index j
    nxt = np.r_[np.arange(1, m), 0]
    succ = np.empty(m, np.int64)
    succ[sr] = sr[nxt]
    wid, nwords = word_ids(text, off, wlen, n)
    wid_r = np.empty(m, np.int64)
    wid_r[sr] = wid
    wl_r = np.empty(m, np.int64)
    wl_r[sr] = wlen
    r["distinct_words"] = nwords

    tr = np.diff(succ) == 1
    lab = tr & (wid_r[1:] == wid_r[:-1])
    for name, brk in (("pieces_unlab", ~tr), ("pieces_lab", ~lab)):
        st = np.r_[0, np.flatnonzero(brk) + 1]
        ln = np.diff(np.r_[st, m])
        r[name] = int(len(st))
        r[name + "_singletons"] = int((ln == 1).sum())
        r[name + "_rows_in_len_ge4"] = int(ln[ln >= 4].sum())
    st = np.r_[0, np.flatnonzero(~lab) + 1]
    ln = np.diff(np.r_[st, m])

    # level 2: one elimination step per labelled piece, removing its image rows
    prk = int(rk[p])
    img0 = succ[st]
    # image of piece q is [img0[q], img0[q] + ln[q]) in S-rank (a labelled piece maps onto consecutive ranks)
    raw = []
    pair_count = {}
    for q in range(len(st)):
        a, l, i0 = int(st[q]), int(ln[q]), int(img0[q])
        if i0 <= prk < i0 + l:
            continue
        img = np.arange(i0, i0 + l) % m
        ws, ls = int(wid_r[a]), int(wl_r[a])
        wi = wid_r[img]
        li = wl_r[img]
        merged_len = ls + li
        long_cross = int(((ls <= 16) & (merged_len > 16)).sum())
        # distinct merged words (source word, image word) of the piece with their merged lengths
        pairs = {}
        for w2, l2 in zip(wi.tolist(), li.tolist()):
            pairs[(ws, w2)] = ls + l2
        for pp in pairs:
            pair_count[pp] = pair_count.get(pp, 0) + 1
        # bands of the merged rows: breaks in (successor of image, image word) over the image interval
        s2 = succ[img]
        nb = 1 + int(((np.diff(s2) != 1) | (np.diff(wi) != 0)).sum()) if l > 1 else 1
        raw.append((l, pairs, long_cross, nb))
    # puts amortised over every piece that needs the same merged word: a lower bound on the puts of ANY
    # selection (a merged word used by the selection is put once and shared by at most all its pieces)
    pieces = []
    for l, pairs, long_cross, nb in raw:
        p16 = sum(1.0 / pair_count[pp] for pp, x in pairs.items() if x <= 16)
        pgt = sum(1.0 / pair_count[pp] for pp, x in pairs.items() if x > 16)
        pby = sum(x / pair_count[pp] for pp, x in pairs.items())
        pieces.append((l, len(pairs), p16, pgt, pby, long_cross, nb))
    P = np.array(pieces, np.float64).reshape(-1, 7)
    SCR.mkdir(parents=True, exist_ok=True)
    np.save(SCR / f"alg_level2_{b[0]}-b{b[1]}.npy", P)
    r["level2_pieces"] = int(len(P))

    # types along the tour (factorisation family)
    t = (wlen > 1).astype(np.int64)
    r["nonliteral_visits"] = int(t.sum())
    r["type_mispredict"] = {f"H{H}": bayes_mispredict(t, H) for H in (1, 4, 8, 12)}

    # batch / sort inversion
    bits = int(np.ceil(np.log2(m)))
    r["pos_bits"] = bits
    r["radix_passes_11b"] = int(np.ceil(bits / 11))

    # identifier streaks (maximal literal runs along the tour, cyclic ignored)
    lit = wlen == 1
    d = np.diff(np.r_[0, lit.astype(np.int8), 0])
    s0 = np.flatnonzero(d == 1)
    e0 = np.flatnonzero(d == -1)
    sl = e0 - s0
    idm = (sl >= 33) & (sl <= 64)
    r["literal_visits"] = int(lit.sum())
    r["ident_visits"] = int(sl[idm].sum())
    r["ident_streaks"] = int(idm.sum())
    ident_off = np.concatenate([off[a:e] for a, e in zip(s0[idm], e0[idm])]) if idm.any() else np.zeros(0, np.int64)
    r["ident_hex_bytes"] = int(HEX[text[ident_off]].sum())
    r["streak_visits_ge2"] = int(sl[sl >= 2].sum())
    r["streaks_ge2"] = int((sl >= 2).sum())
    return r


def main():
    out = []
    for b in blocks():
        r = census(b)
        out.append(r)
        print(json.dumps({k: r[k] for k in ("tag", "idx", "m", "one_cycle", "pieces_unlab", "pieces_lab",
                                             "nonliteral_visits", "ident_visits", "pos_bits")}), flush=True)
    pooled = {}
    for tag in ("x1", "dev"):
        rs = [r for r in out if r["tag"] == tag]
        keys = [k for k in rs[0] if isinstance(rs[0][k], (int, float)) and not isinstance(rs[0][k], bool)
                and k not in ("idx",)]
        pooled[tag] = {k: sum(r[k] for r in rs) for k in keys}
        pooled[tag]["one_cycle_all"] = all(r["one_cycle"] for r in rs)
        pooled[tag]["type_mispredict_mean"] = {
            h: float(np.average([r["type_mispredict"][h] for r in rs], weights=[r["m"] for r in rs]))
            for h in rs[0]["type_mispredict"]}
    (HERE / "out" / "alg_census.json").write_text(json.dumps({"blocks": out, "pooled": pooled}, indent=1) + "\n")
    print(json.dumps(pooled, indent=1))


if __name__ == "__main__":
    main()
