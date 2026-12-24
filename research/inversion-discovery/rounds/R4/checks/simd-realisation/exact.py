#!/usr/bin/env python3
"""R4 check of simd-realisation: end-to-end exactness of the K-T band discovery, and legal-input edge cases.

(a) Captured blocks: run ktsim's K-T serial simulation (balanced K=3, ORIGINAL-end margins, serial starts),
    record each band's word and terminal row, then decode the whole block by the tour of retained rows
    (successor of row x+i = psi[y_term(x)] + i, as Open's wiring uses it) from the primary p, and compare
    with the captured T (verification oracle only).  Includes blocks whose p lies inside a thick run.
(b) Synthetic legal bzip2 pre-RLE1 texts (cyclic BWT built here by prefix doubling, index tie order):
    P1 periodic u^k (k = 3 and k = 40): band discovery must terminate; decoding from p closes after one
       period, and the R1 gcd contract (repeat k times) gives T.
    W1 wide runs: header + (aaaa\\xfb)^70000 + tail -> L runs wider than 65,535 (u16 width/mend/lst fields).
    N1/N2 many pieces: 40/20-byte random tokens, each occurring 17 times; N2 has > 65,536 sub-pieces per
       block (tgt:16 absolute sub-piece index overflows while every width fits u16).
Usage: python3 exact.py captured ID ... | python3 exact.py synthetic
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/simd-realisation")
import blocks as B  # noqa: E402
import ktsim as K  # noqa: E402


def bands_with_words(T, ST, S, SB):
    """Re-walk every band start (one band per lane) collecting bytes and the terminal row."""
    ostart, oend, otype, odelta, obyte = T["ostart"], T["oend"], T["otype"], T["odelta"], T["obyte"]
    spar = ST["spar"]
    x = SB["x"]
    nb = len(x)
    y = x.copy()
    act = np.arange(nb)
    lane_b, lane_s, lane_byte = [], [], []
    step = 0
    yterm = np.full(nb, -1, np.int64)
    while len(act):
        yy = y[act]
        s = np.searchsorted(S, yy, side="right") - 1
        P = spar[s]
        lane_b.append(act); lane_s.append(np.full(len(act), step)); lane_byte.append(obyte[P])
        strip = otype[P] == 1
        yterm[act[~strip]] = yy[~strip]
        y[act[strip]] = yy[strip] + odelta[P[strip]]
        act = act[strip]
        step += 1
    bb = np.concatenate(lane_b); bs = np.concatenate(lane_s); by = np.concatenate(lane_byte)
    o = np.lexsort((bs, bb))
    bb, by = bb[o], by[o]
    wlen = np.bincount(bb, minlength=nb)
    assert (wlen == SB["w"]).all()
    off = np.concatenate(([0], np.cumsum(wlen)))
    return by.astype(np.uint8), off, yterm


def decode(b, T, ST, S, SB):
    psi = np.argsort(b.L, kind="stable")
    words, off, yterm = bands_with_words(T, ST, S, SB)
    x, dr = SB["x"], SB["dr"]
    R = T["R"]
    # successor of band row x+i is psi[y_term + i] = Q_a[I + i] (Open's wiring); y_term + i stays inside the
    # terminal LF(R) block because the margin includes that block's end.
    assert R[psi[yterm]].all()
    sp_of = np.searchsorted(S, yterm, side="right") - 1
    blk_end = T["oend"][ST["spar"][sp_of]]
    assert (yterm + dr < blk_end).all()
    m = int(R.sum())
    out = np.empty(b.n, np.uint8)
    pos = 0
    r = b.p
    visits = 0
    while True:
        k = int(np.searchsorted(x, r, side="right") - 1)
        i = r - int(x[k])
        assert 0 <= i <= int(dr[k])
        wl = int(off[k + 1] - off[k])
        if pos + wl > b.n:
            return dict(ok=False, why="overrun", visits=visits)
        out[pos:pos + wl] = words[off[k]:off[k + 1]]
        pos += wl
        visits += 1
        r = int(psi[int(yterm[k]) + i])
        assert R[r]
        if r == b.p:
            break
        if visits > m:
            return dict(ok=False, why="no closure", visits=visits)
    return dict(visits=visits, m=m, bytes=pos, out=out[:pos])


def check_block(b, with_open=True):
    t0 = time.time()
    T = K.fpiece_table(b)
    a, w, par, S, rounds = K.balance(T)
    ST = K.subtable(T, a, w, par, S)
    owid = T["oend"] - T["ostart"]
    res = dict(n=b.n, m=int(T["R"].sum()), fpieces=len(T["ostart"]), subpieces=len(S),
               max_orig_w=int(owid.max()), max_sub_index=len(S) - 1,
               u16_widths_ok=bool(owid.max() <= 65535), u16_tgt_ok=bool(len(S) <= 65536))
    SB = K.serial_bands(T, ST, S)
    res["bands"] = len(SB["x"])
    res["cover_eq_m"] = bool(int((SB["dr"] + 1).sum()) == res["m"])
    d = decode(b, T, ST, S, SB)
    if "out" not in d:
        res.update(d)
        return res
    res["tour_visits"] = d["visits"]
    res["decoded_bytes"] = d["bytes"]
    out = d["out"]
    if d["bytes"] == b.n:
        res["T_equal"] = bool((out == b.T).all())
    else:                                       # periodic: R1 gcd contract, repeat the closed cycle
        k = b.n // d["bytes"]
        res["period_k"] = k
        res["T_equal_after_gcd_repeat"] = bool(b.n % d["bytes"] == 0 and (np.tile(out, k) == b.T).all())
    res["secs"] = round(time.time() - t0, 1)
    return res


# ------------------------------------------------------------------ synthetic blocks
def cyclic_bwt(T):
    """rows = cyclic rotations sorted, ties by index (stable); returns L, primary (row of rotation 0)."""
    n = len(T)
    rank = T.astype(np.int64)
    sa = np.argsort(rank, kind="stable")
    k = 1
    while k < n:
        key2 = rank[(np.arange(n) + k) % n]
        sa = np.lexsort((np.arange(n), key2, rank))
        r1, r2 = rank[sa], key2[sa]
        new = np.empty(n, np.int64)
        new[sa] = np.cumsum(np.concatenate(([0], (r1[1:] != r1[:-1]) | (r2[1:] != r2[:-1]))))
        rank = new
        if rank.max() == n - 1:
            break
        k *= 2
    sa = np.lexsort((np.arange(n), rank))     # ties (periodic) by index
    L = T[(sa - 1) % n]
    p = int(np.flatnonzero(sa == 0)[0])
    return L.astype(np.uint8), p


def synth_block(T, name):
    L, p = cyclic_bwt(T)
    z = np.zeros(len(T), np.uint32)
    return B.Block(id=-1, n=len(T), p=p, crc=0, L=L, T=T, sa=z, lcp=z), name


def synthetic():
    rng = np.random.default_rng(20261224)
    out = []
    # P1: periodic u^k with k = 3 and k = 40 (pre-RLE1 legal: no 5+ byte runs in u)
    for k_, ulen in ((3, 20000), (40, 2000)):
        u = rng.integers(97, 123, ulen, dtype=np.uint8)
        out.append(synth_block(np.tile(u, k_), f"P1 periodic u^{k_} |u|={ulen}"))
    # W1: wide L runs from a long period-5 RLE1 region
    head = rng.integers(0, 256, 60000, dtype=np.uint8)
    tail = rng.integers(0, 256, 60000, dtype=np.uint8)
    rle = np.tile(np.array([97, 97, 97, 97, 0xFB], np.uint8), 70000)
    out.append(synth_block(np.concatenate((head, rle, tail)), "W1 header + (aaaa\\xfb)^70000 + tail"))
    # N1: many thick runs: 1,300 random 40-byte tokens, each 17 times, shuffled (n = 884,000)
    toks = rng.integers(0, 256, (1300, 40), dtype=np.uint8)
    order = rng.permutation(np.repeat(np.arange(1300), 17))
    out.append(synth_block(toks[order].reshape(-1), "N1 1,300 x 40-byte tokens x 17"))
    # N2: 2,647 random 20-byte tokens, each 17 times (n = 899,980 <= 900,000): > 65,536 sub-pieces
    toks2 = rng.integers(0, 256, (2647, 20), dtype=np.uint8)
    order2 = rng.permutation(np.repeat(np.arange(2647), 17))
    out.append(synth_block(toks2[order2].reshape(-1), "N2 2,647 x 20-byte tokens x 17"))
    for b, name in out:
        t0 = time.time()
        r = check_block(b)
        r["case"] = name
        r["build_secs"] = round(time.time() - t0, 1)
        print(json.dumps(r), flush=True)


if __name__ == "__main__":
    if sys.argv[1] == "captured":
        for a_ in sys.argv[2:]:
            b = B.load(int(a_))
            r = check_block(b)
            r["block"] = int(a_)
            print(json.dumps(r), flush=True)
    else:
        synthetic()
