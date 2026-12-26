#!/usr/bin/env python3
"""Export Open's seal bands per k position (queue rank) for code-equality twins.

Runs the W1 exact elimination replay (waves/W1/short-context-blocks/elim_replay.py, validated there against
research/cost-map/results/block-costs.tsv on 13 counters) and writes, per block, a u32 array band[k] for
k in 0..m (k = queue rank: retained rows in (L byte, row) order, i.e. the seal's side-0 / top coordinate).
A band is a final node cut at queue byte boundaries; every short (2-16 B spelled) word gets a new code per band
(map/open-route.md s2.4d: "No dedup"), literals have code = byte, LONG words are deduplicated by hash.

Validation (asserted): for every k, the source rank x with nxt[x] = y(k) has spelled length lens[x] = node
tape length + 1 and last byte L[y]; all k of one band have the same spelled word (checked by length and
first/last byte on every k, full bytes on a 1-in-64 sample).
Usage: python3 bands_export.py OUTDIR SSET ID ...   (x1 TRAIN or distinct DEV only)
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[3] / "tools"))
sys.path.insert(0, str(HERE.parents[2] / "W1" / "short-context-blocks"))
import blocks as B  # noqa: E402
import elim_replay as R  # noqa: E402


def export(b):
    st, ln, by = b.runs()
    pieces = tuple(R.split_pieces(tuple(zip(by.tolist(), ln.tolist())), b.p, 16))
    thin_canon, _t, _tr, m = R.hist_from_pieces(pieces)
    strips, _dg = R.strips_and_dom_gaps_from_pieces(pieces, b.n)
    arena = R.build_arena_from_strips_rank(b.n, m, thin_canon, strips)
    top, bot, width, wlen, stt = R.eliminate(arena, m)
    nodes = list(top)
    W = np.array([width[u] for u in nodes], np.int64)
    WL = np.array([wlen[u] for u in nodes], np.int64)
    assert W.sum() == m
    TS = np.cumsum(W) - W
    node_of_k = np.repeat(np.arange(len(nodes)), W)
    # retained ranks in row order and their queue rank k
    mask = b.open_retained()
    rows = np.flatnonzero(mask)
    assert len(rows) == m
    Lr = b.L[rows].astype(np.int64)
    order = np.lexsort((np.arange(m), Lr))      # (L byte, row) order -> rank
    k_of_rank = np.empty(m, np.int64)
    k_of_rank[order] = np.arange(m)
    # bands: node cut at byte boundaries -> band id = running index over (node, byte) changes in k order
    byte_of_k = Lr[order]
    newb = np.ones(m, bool)
    newb[1:] = (node_of_k[1:] != node_of_k[:-1]) | (byte_of_k[1:] != byte_of_k[:-1])
    band_of_k = np.cumsum(newb) - 1
    # validation against the frame: source x of target y has spelled length WL[node(k(y))] + 1
    pos = b.sa[rows]
    vis = np.argsort(pos, kind="stable")
    vpos = pos[vis]
    lens = np.empty(m, np.int64)
    lens[vis] = np.diff(np.append(vpos, b.n))
    nxt = np.empty(m, np.int64)
    nxt[vis[:-1]] = vis[1:]
    nxt[vis[-1]] = vis[0]
    src_of_rank = np.empty(m, np.int64)
    src_of_rank[nxt] = np.arange(m)
    src_k = src_of_rank[order]                 # source rank for each k
    assert np.array_equal(lens[src_k], WL[node_of_k] + 1), "spelled length = node tape length + 1"
    T = b.T
    first = T[pos[src_k]]
    last = T[pos[src_k] + lens[src_k] - 1]
    assert np.array_equal(last, byte_of_k), "word ends with the target's L byte"
    # band start k for every k; the spelled word is constant per band (tape word ++ [a])
    bstart = np.flatnonzero(newb)
    st_k = bstart[band_of_k]
    assert np.array_equal(first, first[st_k]), "first byte constant per band"
    Tb = bytes(T)
    for k in range(0, m, 64):
        x, x0 = int(src_k[k]), int(src_k[st_k[k]])
        l = int(lens[x])
        assert Tb[pos[x]:pos[x] + l] == Tb[pos[x0]:pos[x0] + l], "word constant per band"
    nb = int(band_of_k[-1]) + 1
    return band_of_k.astype(np.uint32), dict(m=m, Nf=len(nodes), bands=nb, steps=stt["steps"])


if __name__ == "__main__":
    out = Path(sys.argv[1])
    sset = sys.argv[2]
    (out / sset).mkdir(parents=True, exist_ok=True)
    for a in sys.argv[3:]:
        i = int(a)
        assert (sset == "x1" and i < 117) or (sset == "distinct" and i % 50 == 0), "TRAIN / DEV only"
        b = B.load(i, sset)
        band, info = export(b)
        band.tofile(out / sset / f"b{i:04d}.band")
        print(sset, i, info, flush=True)
