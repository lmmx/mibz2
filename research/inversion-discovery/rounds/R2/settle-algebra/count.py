"""settle-algebra counts and exactness on captured blocks (ANALYSIS: T, sa are oracles used only to
reproduce Open's own tour/visit structure, which the decoder has; nothing here is charged as free).

For each block: post-RLE1 output and stored-CRC check; Open's tour (LIMIT 16 retained rows, forward
return words); long visits (word > LAM bytes); RLE1 frames; KEPT long visits = inert word (no 4 equal
consecutive bytes) and no frame span [s, s+5) intersecting the visit's pre-RLE1 region; per-byte regions
= complement (gaps); chunk counts at granularity g; distinct kept long words (precompute bytes); tiles.
Exactness: block CRC rebuilt from (a) per-distinct-word C_raw terms at position-indexed negative powers,
two-level tables, unreduced 128-bit accumulation, one reduction per tile, Horner across tiles, and
(b) per-byte regions as C_raw(region bytes) terms (VERIFY) -- must equal the stored CRC.
usage: python3 count.py OUT.jsonl ID [ID ...]   (env LAMS="16,32,64", VERIFY=1, CHUNKVERIFY=1)
"""
from __future__ import annotations

import json
import os
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import blocks as B  # noqa: E402
import crcalg as A  # noqa: E402

TILE = int(os.environ.get("TILE", "8192"))
LAMS = [int(x) for x in os.environ.get("LAMS", "16,24,32,48,64").split(",")]
VERIFY = os.environ.get("VERIFY", "1") == "1"
CHUNKVERIFY = os.environ.get("CHUNKVERIFY", "0") == "1"
GRAN = [8, 16, 32, 64]

# two-level negative-power tables: e = 256*a + b  ->  x^(-8e) = An[a] * Bn[b]
BN = [A.xpow_neg(8 * b) for b in range(256)]
_AN = {}


def an(a):
    v = _AN.get(a)
    if v is None:
        v = _AN[a] = A.xpow_neg(8 * 256 * a)
    return v


_K = {}


def KCONST(e):
    """per-position constant x^(32 - 8e) mod P (e may be <= 0 at a tile's first partial chunk)."""
    v = _K.get(e)
    if v is None:
        v = _K[e] = A.xpow(32 - 8 * e) if 32 - 8 * e >= 0 else A.xpow_neg(8 * e - 32)
    return v


def load_lts(i):
    m = {x["id"]: x for x in B.manifest()}[i]
    stem = B.DATA / f"b{i:03d}"
    L = np.fromfile(f"{stem}.L", np.uint8)
    T = np.fromfile(f"{stem}.T", np.uint8)
    sa = np.fromfile(f"{stem}.sa", "<u4")
    return m, L, T, sa


def tour(L, sa, p, n, limit=16):
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    keep = np.repeat(ln <= limit, ln)
    keep[p] = True
    rows = np.flatnonzero(keep)
    t = np.sort(sa[rows].astype(np.int64))
    lens = np.diff(np.append(t, n))
    return t, lens


def max_run_in_words(T, t, lens):
    """for each word [t, t+len): True if it contains 4 equal consecutive bytes (non-inert)."""
    n = len(T)
    q = np.zeros(n, bool)                       # q[j]: T[j..j+3] all equal
    q[: n - 3] = (T[: n - 3] == T[1 : n - 2]) & (T[1 : n - 2] == T[2 : n - 1]) & (T[2 : n - 1] == T[3:])
    cq = np.concatenate(([0], np.cumsum(q)))
    # quartet starting at j inside the word needs j+3 <= t+len-1  ->  j in [t, t+len-3)
    hi = np.maximum(t, t + lens - 3)
    return (cq[hi] - cq[t]) > 0


def chunk_counts(kept_mask_out, N, g):
    """aligned g-byte chunks of the post-RLE1 output: total, fully covered by kept long regions (union),
    and partially covered (folded with a mask)."""
    nc = (N + g - 1) // g
    pad = np.zeros(nc * g, bool)
    pad[:N] = kept_mask_out
    r = pad.reshape(nc, g)
    full = r.all(axis=1)
    anyk = r.any(axis=1)
    return nc, int(full.sum()), int((anyk & ~full).sum())


def process(i):
    t0 = time.time()
    m, L, T, sa = load_lts(i)
    n, p, crc = m["n"], m["primary"], m["crc"]
    fs, fk = A.rle1_frames(T)
    out, pos = A.rle1_decode(T, fs, fk)
    N = len(out)
    crc_ok = A.crc_bzip2(out) == crc
    t, lens = tour(L, sa, p, n)
    assert t[0] == 0 and lens.sum() == n
    mvis = len(t)
    noninert = max_run_in_words(T, t, lens)
    # frame span intersects visit region [t, t+len): frame spans [s, s+5)
    fe = np.zeros(n + 1, np.int64)
    if len(fs):
        np.add.at(fe, fs, 1)
        np.add.at(fe, np.minimum(fs + 5, n), -1)
    cover = np.cumsum(fe)[:n] > 0               # pre-RLE1 byte belongs to a frame span
    cc = np.concatenate(([0], np.cumsum(cover)))
    touched = (cc[t + lens] - cc[t]) > 0
    rec = dict(id=i, n=n, N=N, crc_ok=bool(crc_ok), m=mvis, frames=int(len(fs)), frame_extra=int(fk.sum()))
    cls = dict(literal=int((lens == 1).sum()), inline=int(((lens > 1) & (lens <= 16)).sum()), long=int((lens > 16).sum()),
               long_bytes=int(lens[lens > 16].sum()), inline_bytes=int(lens[(lens > 1) & (lens <= 16)].sum()))
    rec.update(cls)
    rec["long_hist"] = {k: int(((lens > lo) & (lens <= hi)).sum()) for k, lo, hi in
                        [("17_32", 16, 32), ("33_64", 32, 64), ("65_128", 64, 128), ("129_512", 128, 512), ("513p", 512, 1 << 40)]}
    rec["long_hist_bytes"] = {k: int(lens[(lens > lo) & (lens <= hi)].sum()) for k, lo, hi in
                              [("17_32", 16, 32), ("33_64", 32, 64), ("65_128", 64, 128), ("129_512", 128, 512), ("513p", 512, 1 << 40)]}
    for lam in LAMS:
        islong = lens > lam
        kept = islong & ~noninert & ~touched
        r = dict(long=int(islong.sum()), long_bytes=int(lens[islong].sum()),
                 demoted_noninert=int((islong & noninert).sum()), demoted_frame=int((islong & touched & ~noninert).sum()),
                 kept=int(kept.sum()), kept_bytes=int(lens[kept].sum()))
        # distinct kept long words (precompute) by content
        ks = np.flatnonzero(kept)
        Tb = T.tobytes()
        words = {}
        for j in ks.tolist():
            a, l = int(t[j]), int(lens[j])
            words.setdefault(Tb[a:a + l], 0)
        r["distinct"] = len(words)
        r["distinct_bytes"] = int(sum(len(w) for w in words))
        # long-long adjacency in tour order (kept followed directly by kept)
        r["kk_adjacent"] = int((kept[:-1] & kept[1:]).sum())
        # gaps = maximal runs of non-kept visits (per-byte regions) in out coordinates
        nk = ~kept
        starts = np.flatnonzero(nk & np.concatenate(([True], ~nk[:-1])))
        ends = np.flatnonzero(nk & np.concatenate((~nk[1:], [True])))  # inclusive visit index
        gs = pos[t[starts]]
        ge = pos[t[ends] + lens[ends]]
        G = ge - gs
        r["gaps"] = int(len(G))
        r["gap_bytes"] = int(G.sum())
        r["gap_hist"] = {k: int(((G >= lo) & (G < hi)).sum()) for k, lo, hi in
                         [("1_7", 1, 8), ("8_15", 8, 16), ("16_31", 16, 32), ("32_63", 32, 64), ("64_255", 64, 256), ("256p", 256, 1 << 40)]}
        # kept region mask in out coordinates
        km = np.zeros(N + 1, np.int64)
        np.add.at(km, pos[t[ks]], 1)
        np.add.at(km, pos[t[ks] + lens[ks]], -1)
        kmask = np.cumsum(km)[:N] > 0
        assert int(kmask.sum()) == r["kept_bytes"]
        for g in GRAN:
            nc, full, part = chunk_counts(kmask, N, g)
            r[f"chunks{g}"] = nc
            r[f"skip{g}"] = full
            r[f"partial{g}"] = part
            # per-region skippable (chunks fully inside ONE kept visit), for the flip-based skip map
            a0 = (pos[t[ks]] + g - 1) // g
            a1 = pos[t[ks] + lens[ks]] // g
            r[f"skipreg{g}"] = int(np.maximum(a1 - a0, 0).sum())
            r[f"gapchunks{g}"] = int(((G + g - 1) // g).sum())   # unaligned per-gap folding
        rec[f"lam{lam}"] = r
    # tiles: cut at visit boundaries once >= TILE post-RLE1 bytes
    vend = pos[t + lens]
    vstart = pos[t]
    tiles = []
    s = 0
    while s < mvis:
        e = int(np.searchsorted(vend, vstart[s] + TILE, side="left"))
        e = min(e, mvis - 1)
        tiles.append((s, e))
        s = e + 1
    rec["tiles"] = len(tiles)
    rec["tiles_with_frame"] = int(sum(1 for (a, b) in tiles if (cc[t[b] + lens[b]] - cc[t[a]]) > 0))
    if VERIFY:
        lam = 16
        islong = lens > lam
        kept = islong & ~noninert & ~touched
        Tb = T.tobytes()
        ob = out.tobytes()
        dic = {}
        block_raw = 0
        ntiles_red = 0
        for (a, b) in tiles:
            ts = int(vstart[a])
            acc = 0
            j = a
            while j <= b:
                if kept[j]:
                    w = Tb[int(t[j]):int(t[j] + lens[j])]
                    c = dic.get(w)
                    if c is None:
                        c = dic[w] = A.crc_raw(w)          # precomputed once per distinct word
                    e = int(vend[j]) - ts
                    acc ^= A.clmul(A.clmul(c, BN[e & 255]), an(e >> 8))
                    j += 1
                else:
                    k = j
                    while k + 1 <= b and not kept[k + 1]:
                        k += 1
                    gs_, ge_ = int(vstart[j]), int(vend[k])
                    if CHUNKVERIFY:
                        # kernel-faithful: aligned 16-byte chunks of the output, bytes outside [gs_, ge_) masked
                        # to zero; chunk = hi64 || lo64; each half times its per-position 32-bit constant
                        # K[e] = x^(32 - 8e) mod P (e = end offset of the half from the tile start, negative
                        # power), XOR-accumulated unreduced (<= 96 bits); one reduction per tile.
                        c0 = gs_ // 16
                        c1 = (ge_ + 15) // 16
                        for c16 in range(c0, c1):
                            lo, hi = max(16 * c16, gs_), min(16 * c16 + 16, ge_)
                            chunk = bytearray(16)
                            chunk[lo - 16 * c16:hi - 16 * c16] = ob[lo:hi]
                            v = int.from_bytes(chunk, "big")
                            vh, vl = v >> 64, v & ((1 << 64) - 1)
                            eh = 16 * c16 + 8 - ts          # end offset of the high half
                            el = 16 * c16 + 16 - ts         # end offset of the low half
                            for vv, ee in ((vh, eh), (vl, el)):
                                if vv:
                                    kk = KCONST(ee)
                                    pr = A.clmul(vv, kk)
                                    assert pr.bit_length() <= 96
                                    acc ^= pr
                    else:
                        cr = A.crc_raw(ob[gs_:ge_])
                        e = ge_ - ts
                        acc ^= A.clmul(A.clmul(cr, BN[e & 255]), an(e >> 8))
                    j = k + 1
            assert acc.bit_length() <= 128
            Lt = int(vend[b]) - ts
            tile_raw = A.mulmod(A.pmod(acc), A.xpow(8 * Lt))
            ntiles_red += 1
            block_raw = A.pmod(A.clmul(block_raw, A.xpow(8 * Lt)) ^ tile_raw)
        rec["verify_crc"] = A.crc_from_raw(block_raw, N) == crc
        rec["verify_mode"] = "chunk16-kernel" if CHUNKVERIFY else "region"
        rec["dict_words"] = len(dic)
    rec["sec"] = round(time.time() - t0, 1)
    return rec


if __name__ == "__main__":
    outp = sys.argv[1]
    ids = [int(x) for x in sys.argv[2:]]
    with open(outp, "a") as f:
        for i in ids:
            r = process(i)
            f.write(json.dumps(r) + "\n")
            f.flush()
            print(i, "crc_ok", r["crc_ok"], "verify", r.get("verify_crc"), "m", r["m"], "long", r["long"],
                  "kept16", r["lam16"]["kept"], "frames", r["frames"], "sec", r["sec"], flush=True)
