"""R6 identifier-io-bound, part 1: how random is the identifier sub-permutation? (ANALYSIS ONLY)

Oracles sa, T, lcp are used only to place Open's visits in time and to count; nothing here is a decoder.

Identifier visits I (census-tour 2.2 convention): literal visits (return word = 1 byte) in maximal literal
streaks of >= 32 consecutive literal visits in tour order (tour = Open retained rows by time, linear from p).
Inside a streak consecutive visits are consecutive text positions t, t+1 and rows x_t -> x_{t+1} = psi(x_t).
A *probe* is the table read a chain-following decoder makes at visit j (row tr[j]) to learn tr[j+1].

Coordinates (where the entry of a row lives in a row-ordered table) and densities (bytes per entry):
  row   : global row index, L column / full psi table            (n entries)
  R     : Open retained rank (D order), Open's link table          (m entries, 4 B)
  K     : rank among rA_id rows (retained, F byte in [0-9a-fA-F$-]) (identifier-core's F-bucket class)
  I     : rank among identifier rows only (the smallest one-probe successor table; needs the class exactly)
Units: 64 B line, 4 KiB page, 32 KiB (L1d), 256 KiB (L2).

Usage: python3 idrand.py OUT.jsonl BLOCK [BLOCK ...]     (<= 8 blocks)
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402

A_ID = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF$-":
    A_ID[ch] = True

UNITS = {"line64": 64, "page4k": 4096, "l1_32k": 32768, "l2_256k": 262144}
TABLES = [  # (name, coordinate, bytes per entry)
    ("row@1B", "row", 1.0),
    ("row@4B", "row", 4.0),
    ("R@4B", "R", 4.0),
    ("K@4B", "K", 4.0),
    ("K@3B", "K", 3.0),
    ("I@4B", "I", 4.0),
    ("I@2B", "I", 2.0),
    ("I@0.5B", "I", 0.5),
]


def runs_of_true(x):
    d = np.diff(np.concatenate(([0], x.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    return s, e - s


def entropy(counts):
    c = counts[counts > 0].astype(np.float64)
    p = c / c.sum()
    return float(-(p * np.log2(p)).sum())


def mutual_info(a, b, na, nb):
    joint = np.bincount(a * nb + b, minlength=na * nb).reshape(na, nb)
    ha = entropy(joint.sum(1))
    hb = entropy(joint.sum(0))
    hab = entropy(joint.ravel())
    return ha + hb - hab, hb


def one(i, rng):
    t0 = time.time()
    b = B.load(i)
    n = b.n
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    assert tt[0] == 0 and tr[0] == b.p
    lit = tl == 1
    s_, l_ = runs_of_true(lit)
    keep = l_ >= 32
    ss, ll = s_[keep], l_[keep]
    W = int(len(ss))
    vis = np.concatenate([np.arange(a, a + k) for a, k in zip(ss, ll)])  # visit indices of I
    NI = int(len(vis))
    # steps inside streaks: (j, j+1) both in the same streak
    src_v = np.concatenate([np.arange(a, a + k - 1) for a, k in zip(ss, ll)])
    tgt_v = src_v + 1
    I_rows_sorted = np.sort(tr[vis])
    # coordinates
    Fbyte_R = b.T[b.sa[R].astype(np.int64)]
    Kmask_R = A_ID[Fbyte_R]
    K_rank_of = np.full(n, -1, np.int64)
    K_rank_of[R[Kmask_R]] = np.arange(int(Kmask_R.sum()))
    nK = int(Kmask_R.sum())

    def coord(rows, c):
        if c == "row":
            return rows.astype(np.int64)
        if c == "R":
            return rank_of[rows]
        if c == "K":
            return K_rank_of[rows]
        if c == "I":
            return np.searchsorted(I_rows_sorted, rows)
        raise ValueError(c)

    out = dict(id=i, n=n, m=m, NI=NI, W=W, steps=int(len(src_v)), nK=nK,
               I_rows_in_K=float((K_rank_of[tr[vis]] >= 0).mean()))
    srow, trow = tr[src_v], tr[tgt_v]
    same = {}
    foot = {}
    for name, c, d in TABLES:
        cs, ctg = coord(srow, c), coord(trow, c)
        ok = (cs >= 0) & (ctg >= 0)
        cs, ctg = cs[ok], ctg[ok]
        cn = ctg[rng.permutation(len(ctg))]  # null: targets shuffled among steps
        row = {}
        for un, U in UNITS.items():
            us = np.floor(cs * d / U).astype(np.int64)
            ut = np.floor(ctg * d / U).astype(np.int64)
            un_ = np.floor(cn * d / U).astype(np.int64)
            row[un] = dict(obs=float((us == ut).mean()), null=float((us == un_).mean()))
        same[name] = row
        # footprint of the probes (all I visits) in this table
        pc = coord(tr[vis], c)
        pc = pc[pc >= 0]
        lines = np.unique(np.floor(pc * d / 64).astype(np.int64))
        span_entries = {"row": n, "R": m, "K": nK, "I": NI}[c]
        foot[name] = dict(lines=int(len(lines)), bytes=int(len(lines) * 64), table_bytes=float(span_entries * d),
                          probes_per_line=float(len(pc) / max(1, len(lines))))
    out["same_unit"] = same
    out["footprint"] = foot
    # step-length structure in I coordinates
    cs, ctg = coord(srow, "I"), coord(trow, "I")
    dist = np.abs(ctg - cs)
    distn = np.abs(ctg[rng.permutation(len(ctg))] - cs)
    out["log2dist_I"] = dict(obs_mean=float(np.log2(dist + 1).mean()), null_mean=float(np.log2(distn + 1).mean()),
                             obs_p10=float(np.percentile(dist, 10)), obs_p50=float(np.percentile(dist, 50)),
                             log2_NI=float(np.log2(NI)))
    # coarse mutual information between source and target positions (I coordinates)
    mi = {}
    for nb in (16, 64, 1024):
        a = np.minimum(cs * nb // NI, nb - 1)
        c2 = np.minimum(ctg * nb // NI, nb - 1)
        I_ab, H_b = mutual_info(a, c2, nb, nb)
        a_n = a[rng.permutation(len(a))]
        I_n, _ = mutual_info(a_n, c2, nb, nb)
        mi[str(nb)] = dict(MI=I_ab, H_tgt=H_b, MI_null=I_n)
    out["mi_I"] = mi
    # monotonicity per source F bucket (psi is increasing on each F bucket)
    fb = b.T[tt[src_v]]  # F byte of source = T[t]
    o = np.lexsort((srow, fb))
    fbo, tgo = fb[o], trow[o]
    samebk = fbo[1:] == fbo[:-1]
    out["monotone_frac"] = float((tgo[1:][samebk] > tgo[:-1][samebk]).mean())
    # expansion: target gap / source gap for consecutive sources in the same bucket (I coords)
    cso, cto = cs[o], ctg[o]
    gs = (cso[1:] - cso[:-1])[samebk]
    gt = (cto[1:] - cto[:-1])[samebk]
    out["bucket_gap_I"] = dict(src_med=float(np.median(gs)), tgt_med=float(np.median(gt)),
                               ratio_med=float(np.median(gt / np.maximum(gs, 1))))
    out["F_alphabet_of_I"] = int(len(np.unique(b.T[tt[vis]])))
    out["hex_share_of_I_bytes"] = float(A_ID[b.T[tt[vis]]].mean())
    # copy coverage of identifier bytes (LZ77, exact linear self-referential greedy parse)
    LPF, _, _ = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    ph = np.searchsorted(st, tt[vis], side="right") - 1
    plen = ln[ph]
    cov = {str(k): float((plen >= k).mean()) for k in (2, 4, 8, 16, 32)}
    out["lz77"] = dict(z=int(len(st)), id_bytes_in_phrase_ge=cov,
                       phrases_meeting_I=int(len(np.unique(ph))),
                       phrases_meeting_I_ge8=int(len(np.unique(ph[plen >= 8]))),
                       I_bytes_not_in_ge8=int((plen < 8).sum()), I_bytes_not_in_ge16=int((plen < 16).sum()))
    lcp = b.lcp.astype(np.int64)
    xv = tr[vis]
    nbl = np.maximum(lcp[xv], lcp[(xv + 1) % n])
    out["uniq_share"] = {str(k): float((nbl < k).mean()) for k in (4, 8, 16, 32)}
    # same-unit fractions restricted to steps whose source is unique (no other occurrence of its next 8 bytes)
    xs = tr[src_v]
    uq = np.maximum(lcp[xs], lcp[(xs + 1) % n]) < 8
    su = {}
    for name, c, d in TABLES:
        cs2, ct2 = coord(srow[uq], c), coord(trow[uq], c)
        ok = (cs2 >= 0) & (ct2 >= 0)
        cs2, ct2 = cs2[ok], ct2[ok]
        cn2 = ct2[rng.permutation(len(ct2))]
        su[name] = {un: dict(obs=float((np.floor(cs2 * d / U) == np.floor(ct2 * d / U)).mean()),
                             null=float((np.floor(cs2 * d / U) == np.floor(cn2 * d / U)).mean()))
                    for un, U in UNITS.items()}
    out["same_unit_uniq8"] = su
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    dst = sys.argv[1]
    ids = [int(x) for x in sys.argv[2:]]
    assert 1 <= len(ids) <= 8
    rng = np.random.default_rng(20261224)
    with open(dst, "w") as f:
        for i in ids:
            r = one(i, rng)
            f.write(json.dumps(r) + "\n")
            f.flush()
            print(i, "NI", r["NI"], "W", r["W"], "secs", r["secs"], file=sys.stderr)
