"""Checker recount of settle-algebra's decisive counts on captured blocks (own code; numpy).

Per block: stored-CRC check of the post-RLE1 output (own table CRC + own unrle transcription); Open's tour
(LIMIT 16 + mark); long visits (> 16 B); kept by the DECODER rule (long, inert, no frame count byte inside the
word) and by the candidate's count.py rule (no frame span touching); 16-B chunks of the output fully covered by
kept bytes (union), partially covered, folded; gaps; kept|kept seams; 8 KiB tiles cut at visit boundaries; tiles
with a frame; and the dictionary the precompute must cover: LONG BANDS (census-tour band definition, the one
P8 verified against Open's sealed bands) and their bytes, versus content-distinct long words.
ANALYSIS ORACLES: T, sa, isa only reproduce Open's own tour/bands (which the decoder has); nothing charged free.
usage: python3 counts.py ID [ID ...]   -> one JSON line per block
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R2/checks/settle-algebra")
from exact import TAB, unrle_ref  # noqa: E402  (own table + own unrle transcription)

TABA = np.array(TAB, np.uint64)


def crc_bzip2_np(out: bytes) -> int:
    reg = 0xFFFFFFFF
    t = TAB
    for b in out:
        reg = ((reg << 8) & 0xFFFFFFFF) ^ t[((reg >> 24) ^ b) & 0xFF]
    return reg ^ 0xFFFFFFFF


def process(i: int, limit=16, lam=16, g=16, tile=8192):
    t0 = time.time()
    b = B.load(i)
    n, p = b.n, b.p
    T = b.T
    Tb = T.tobytes()
    out, frames = unrle_ref(Tb)
    N = len(out)
    crc_ok = crc_bzip2_np(out) == b.crc
    fs = np.array([f[0] for f in frames], np.int64)
    fk = np.array([f[1] for f in frames], np.int64)
    # pre -> post positions
    rep = np.ones(n, np.int64)
    if len(fs):
        rep[fs + 4] = fk
    pos = np.concatenate(([0], np.cumsum(rep)))
    assert pos[-1] == N
    # Open's tour
    mask = b.open_retained(limit)
    rows, t, lens = b.tour(mask)
    assert t[0] == 0 and lens.sum() == n
    m = len(t)
    # inert / count byte / frame span per word
    q = np.zeros(n, bool)
    q[: n - 3] = (T[: n - 3] == T[1: n - 2]) & (T[1: n - 2] == T[2: n - 1]) & (T[2: n - 1] == T[3:])
    cq = np.concatenate(([0], np.cumsum(q)))
    hi = np.maximum(t, t + lens - 3)
    noninert = (cq[hi] - cq[t]) > 0
    cbm = np.zeros(n, bool)
    if len(fs):
        cbm[fs + 4] = True
    ccb = np.concatenate(([0], np.cumsum(cbm)))
    has_cb = (ccb[t + lens] - ccb[t]) > 0
    span = np.zeros(n + 1, np.int64)
    if len(fs):
        np.add.at(span, fs, 1)
        np.add.at(span, np.minimum(fs + 5, n), -1)
    cov = np.cumsum(span)[:n] > 0
    ccov = np.concatenate(([0], np.cumsum(cov)))
    touched = (ccov[t + lens] - ccov[t]) > 0
    islong = lens > lam
    kept = islong & ~noninert & ~has_cb            # decoder rule
    kept_cand = islong & ~noninert & ~touched      # count.py rule
    ks = np.flatnonzero(kept)
    # kept bytes in post coordinates
    km = np.zeros(N + 1, np.int64)
    np.add.at(km, pos[t[ks]], 1)
    np.add.at(km, pos[t[ks] + lens[ks]], -1)
    kmask = np.cumsum(km)[:N] > 0
    nc = (N + g - 1) // g
    pad = np.zeros(nc * g, bool)
    pad[:N] = kmask
    r2 = pad.reshape(nc, g)
    full = r2.all(axis=1)
    anyk = r2.any(axis=1)
    skip = int(full.sum())
    partial = int((anyk & ~full).sum())
    # chunks fully inside one kept word; kept words with no full chunk
    a0 = (pos[t[ks]] + g - 1) // g
    a1 = pos[t[ks] + lens[ks]] // g
    inone = np.maximum(a1 - a0, 0)
    kk = int((kept[:-1] & kept[1:]).sum())
    seam_chunks = skip - int(inone.sum())
    # gaps
    nk = ~kept
    gstart = np.flatnonzero(nk & np.concatenate(([True], ~nk[:-1])))
    gend = np.flatnonzero(nk & np.concatenate((~nk[1:], [True])))
    G = pos[t[gend] + lens[gend]] - pos[t[gstart]]
    # tiles (post bytes, cut at visit boundaries once >= tile)
    vend = pos[t + lens]
    vstart = pos[t]
    tiles = 0
    twf = 0
    s = 0
    while s < m:
        e = int(np.searchsorted(vend, vstart[s] + tile, side="left"))
        e = min(e, m - 1)
        tiles += 1
        if ccb[t[e] + lens[e]] - ccb[t[s]] > 0:
            twf += 1
        s = e + 1
    # ---- bands (census-tour definition) -> LONG dictionary entries
    sa = b.sa.astype(np.int64)
    isa = b.isa()
    st, ln, _ = b.runs()
    rowsR = np.flatnonzero(mask)
    tR = sa[rowsR]
    vis = np.sort(tR)
    kk_ = np.searchsorted(vis, tR, side="right")
    nxt = np.where(kk_ < m, vis[np.minimum(kk_, m - 1)], vis[0] + n)
    w = nxt - tR
    head = np.zeros(n, bool)
    head[st] = True
    Ht = head[isa].astype(np.int64)
    CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    F = np.sort(b.L, kind="stable")
    a_, a2 = rowsR[:-1], rowsR[1:]
    wa, wa2 = w[:-1], w[1:]
    t2 = tR[1:]
    hc = CH[t2 + wa2] - CH[t2 + 1]
    same = (a2 == a_ + 1) & (wa == wa2) & (hc == 0) & (F[a_] == F[a2])
    bstart = np.concatenate(([True], ~same))
    bw = w[bstart]
    bt = tR[bstart]
    long_b = bw > lam
    # inert per long band (its word = T[bt, bt+bw) cyclic; bw <= n)
    def inert_word(tt, ww):
        seg = Tb[tt:tt + ww] if tt + ww <= n else Tb[tt:] + Tb[: tt + ww - n]
        return not any(seg[j] == seg[j + 1] == seg[j + 2] == seg[j + 3] for j in range(len(seg) - 3)), seg
    lb_t, lb_w = bt[long_b], bw[long_b]
    n_inert_bands, inert_band_bytes = 0, 0
    contents = set()
    for tt, ww in zip(lb_t.tolist(), lb_w.tolist()):
        ok, seg = inert_word(tt, ww)
        contents.add(seg)
        if ok:
            n_inert_bands += 1
            inert_band_bytes += ww
    kept_contents = set(Tb[a:a + l] for a, l in zip(t[ks].tolist(), lens[ks].tolist()))
    rec = dict(id=i, n=n, N=N, crc_ok=bool(crc_ok), m=m, frames=len(frames),
               long=int(islong.sum()), long_bytes=int(lens[islong].sum()),
               noninert=int((islong & noninert).sum()), countbyte_demoted=int((islong & ~noninert & has_cb).sum()),
               touched_cand=int((islong & ~noninert & touched).sum()),
               kept=int(kept.sum()), kept_cand=int(kept_cand.sum()), kept_bytes=int(lens[ks].sum()),
               chunks=int(nc), skip=skip, partial=partial, folded=int(nc - skip),
               kept_no_full_chunk=int((inone == 0).sum()), seam_chunks=seam_chunks,
               kk=kk, seams=int(2 * len(ks) - kk), gaps=int(len(G)), gap_bytes=int(G.sum()),
               tiles=tiles, tiles_with_frame=twf,
               bands=int(bstart.sum()), long_bands=int(long_b.sum()), long_band_bytes=int(lb_w.sum()),
               inert_long_bands=n_inert_bands, inert_long_band_bytes=inert_band_bytes,
               long_content_distinct=len(contents), kept_content_distinct=len(kept_contents),
               kept_content_bytes=int(sum(len(x) for x in kept_contents)),
               sec=round(time.time() - t0, 1))
    return rec


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(process(int(a))), flush=True)
