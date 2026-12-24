#!/usr/bin/env python3
"""wire_census.py (paid-inversion-climb, INV1 cell `wiring`): build-free counts of Bands+ThinQ -> Links.

For each of the 16 shared captures it rebuilds the shipped band list (bands_census.shipped: arena,
right-end elimination, seal split; exact against block-costs.tsv on the x1 blocks) and the reference
successor queue q[k] (d-rank of the k-th thin row in (L-byte, row) order), then counts, for the shipped
k-order wiring and for a bottom-order (dst-order) wiring of the same bands:

  * spans and span classes (1-3, 4-7, 8-16, >16) of the wire_fwd_overlap kernel;
  * Links (edges[..m], u32) line touches: shipped = sum over bands of the 64-B lines the band's stores
    cover (a line shared by two bands is touched twice, at different times); dst-order = ceil(4m/64)
    lines, each completed by one sequential pass;
  * ThinQ (u16, chunks of 1008 usable ranks in 2048-B strides) line touches in both orders, the bands
    that straddle a chunk end (shipped slow path) and an epoch (65,536-rank) cut;
  * AA bands (successor ranks meet J(a,1) = [ret_start[a], ret_start[a+1])), RLE1's interval set;
  * final arena nodes and pieces per node (a dst-order emitter splits a node at byte ends of its
    top (k) range, so it needs the node's top coordinate and its byte);
  * an LRU screen (UNKNOWN class, never a time): misses of the scattered array alone in each order
    against 512-line (L1D) and 4096-line (L2) LRU, every other access ignored;
  * the hot prefix of edges (hdr + arena words the construction touched this block) and the cold
    remainder that wiring is the first to touch in the block.

    python3 wire_census.py            # all 16 blocks, then totals per tag
"""
import sys
from collections import OrderedDict
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from bands_census import shipped  # noqa: E402

INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

CHUNK = 1008          # usable u16 ranks a ThinQ chunk (outq.rs OutQMeta<1008, 1024>)
STRIDE_B = 2048       # bytes a chunk
LINE = 64


def lru_misses(seq, cap):
    od = OrderedDict()
    miss = 0
    for x in seq:
        if x in od:
            od.move_to_end(x)
        else:
            miss += 1
            od[x] = None
            if len(od) > cap:
                od.popitem(last=False)
    return miss


def census(b):
    B = load(b)
    n = B.n
    L = np.asarray(B.L)
    thin = np.asarray(B.thin)
    sh = shipped(B)
    bands = sh["bands"]
    m = int(thin.sum())
    # reference queue: q[k] = d-rank of the k-th thin row in (byte, row) order
    drank = np.cumsum(thin) - 1
    rows = np.flatnonzero(thin)
    order = np.lexsort((rows, L[rows]))
    q = drank[rows[order]].astype(np.int64)
    tc = np.bincount(L[rows], minlength=256)
    K = np.concatenate([[0], np.cumsum(tc)])            # k start of byte a
    # J(a,1): d-ranks of thin rows in F-bucket a
    cnt = np.bincount(L, minlength=256)
    C = np.concatenate([[0], np.cumsum(cnt)])
    ret_start = np.searchsorted(rows, C)                # thin rows before C[a]
    ks = np.array([0] + [kb[0] for kb in bands[:-1]], np.int64)
    ke = np.array([kb[0] for kb in bands], np.int64)
    dst = np.array([kb[1] for kb in bands], np.int64)
    span = ke - ks
    byte = np.searchsorted(K, ks, side="right") - 1
    assert (K[byte] <= ks).all() and (ke <= K[byte + 1]).all()
    nb = len(bands)
    # span classes of fill_fwd_overlap
    cls = np.array([(span <= 3).sum(), ((span >= 4) & (span <= 7)).sum(),
                    ((span >= 8) & (span <= 16)).sum(), (span > 16).sum()])
    # Links lines
    l0 = (dst * 4) // LINE
    l1 = ((dst + span) * 4 - 1) // LINE
    ship_lines = int((l1 - l0 + 1).sum())
    d_lines = (4 * m + LINE - 1) // LINE
    shared = ship_lines - d_lines                        # second touches of band-boundary lines
    # ThinQ lines
    o0 = ks - K[byte]
    o1 = ke - K[byte] - 1
    straddle_chunk = int(((o0 // CHUNK) != (o1 // CHUNK)).sum())
    qf, ql = q[ks], q[ke - 1]
    straddle_epoch = int(((qf >> 16) != (ql >> 16)).sum())

    def qline(a, o):
        return (int(a), int(o // CHUNK), int((o % CHUNK) * 2 // LINE))

    q_touch = []      # per band list of queue line ids
    e_touch = []      # per band list of edges line ids
    for i in range(nb):
        a = byte[i]
        lines = []
        prev = None
        for o in range(int(o0[i]), int(o1[i]) + 1, 8):
            x = qline(a, o)
            if x != prev:
                lines.append(x); prev = x
        x = qline(a, int(o1[i]))
        if x != prev:
            lines.append(x)
        q_touch.append(lines)
        e_touch.append(list(range(int(l0[i]), int(l1[i]) + 1)))
    q_lines_band = sum(len(t) for t in q_touch)
    dorder = np.argsort(dst, kind="stable")
    assert (np.diff(dst[dorder]) > 0).all()
    # LRU screens on the scattered array alone
    ship_e = [x for t in e_touch for x in t]
    d_q = [x for i in dorder.tolist() for x in q_touch[i]]
    k_q = [x for t in q_touch for x in t]
    scr = dict(
        ship_edges_l1=lru_misses(ship_e, 512), ship_edges_l2=lru_misses(ship_e, 4096),
        dord_queue_l1=lru_misses(d_q, 512), dord_queue_l2=lru_misses(d_q, 4096),
        kord_queue_l1=lru_misses(k_q, 512))
    # AA bands (overlap of [qf, ql] with J(a,1))
    lo, hi = ret_start[byte], ret_start[byte + 1]
    aa = int(((qf < hi) & (ql >= lo) & (hi > lo)).sum())
    # nodes and pieces: consecutive bands from the same top node share (dst - k) and are adjacent in k
    same_node = (dst[1:] - ks[1:] == dst[:-1] - ks[:-1]) & (ks[1:] == ke[:-1]) & (byte[1:] != byte[:-1])
    pieces_extra = int(same_node.sum())
    ns = sh["ns"]
    hot_words = 4 * ns + 8 * (sh["init_nodes"] + 1)
    cold_words = max(0, m - hot_words)
    return dict(tag=f"{b[0]}-b{b[1]}", n=n, m=m, bands=nb, span_mean=round(float(span.mean()), 2),
                c1_3=int(cls[0]), c4_7=int(cls[1]), c8_16=int(cls[2]), c17=int(cls[3]),
                ship_lines=ship_lines, d_lines=d_lines, shared=shared, q_lines=q_lines_band,
                q_dist=len(set(k_q)), chunk_x=straddle_chunk, epoch_x=straddle_epoch, aa=aa,
                split_nodes=pieces_extra, final=sh["final"], hot_w=hot_words, cold_w=cold_words, **scr)


def main():
    tot = {}
    for b in blocks():
        r = census(b)
        print(" ".join(f"{k}={v}" for k, v in r.items()), flush=True)
        t = tot.setdefault(r["tag"][:2], {})
        for k, v in r.items():
            if isinstance(v, int):
                t[k] = t.get(k, 0) + v
    for tag, t in tot.items():
        print("TOTAL", tag, " ".join(f"{k}={v}" for k, v in t.items()))
        m, nb = t["m"], t["bands"]
        print("RATIO", tag, " ".join(f"{k}={v:.4f}" for k, v in dict(
            rows_band=m / nb, ship_lines_band=t["ship_lines"] / nb, d_lines_band=t["d_lines"] / nb,
            shared_band=t["shared"] / nb, q_lines_band=t["q_lines"] / nb, chunk_x=t["chunk_x"] / nb,
            epoch_x=t["epoch_x"] / nb, aa=t["aa"] / nb, split_nodes=t["split_nodes"] / nb,
            c1_3=t["c1_3"] / nb, c4_7=t["c4_7"] / nb, c8_16=t["c8_16"] / nb, c17=t["c17"] / nb,
            ship_e_l2miss_line=t["ship_edges_l2"] / t["d_lines"],
            ship_e_l1miss_band=t["ship_edges_l1"] / nb,
            dq_l1miss_band=t["dord_queue_l1"] / nb, dq_l2miss_band=t["dord_queue_l2"] / nb,
            kq_l1miss_band=t["kord_queue_l1"] / nb, cold_frac=t["cold_w"] / m).items()))


if __name__ == "__main__":
    main()
