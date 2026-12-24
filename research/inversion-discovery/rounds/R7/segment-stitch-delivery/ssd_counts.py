"""R7 segment-stitch-delivery: counts for text-order delivery of copy-parse records (build-free).

ANALYSIS ORACLES: sa, lcp, T, isa are used for COUNTING only (the parse, its records and their text order
are oracle quantities here; nothing below is a decoder input).

Per block (one JSON line on stdout):
  * the walk law psi[isa[t]] == isa[t+1] and Lemma S (record successor row == psi(end row) == isa[t_{i+1}])
  * z (greedy LZ77, census-text ct.lpf/ct.greedy), record-table bytes at 8/12/16 B vs the i9 256 KiB L2
  * disorder of the cheapest discovery order (row order of start rows) against text order: ascending runs
  * successor locality in rows and in row-ordered record indices (what a successor chase touches)
  * anchor rules -> segments: index arithmetic over records (K = 16/96/256/1024, Open lanes.rs style),
    Open-style retained-row anchors (K = 16/96), F-bucket heads, primary only; records split at anchors,
    segment balance, lane makespan efficiency (8/12 lanes, segments taken in anchor order)
  * sources across segments (nearest-in-rank maximal source, ct.lpf SRC) and the exact segment-local
    LZ77 phrase count z_seg(K) (sources restricted to the phrase's own segment, phrases cut at anchors)
  * RLE1 patterns split by an anchor (s < a <= s+4)

usage: python3 ssd_counts.py [--zseg K1,K2,...] BLOCK... > out.jsonl
"""
from __future__ import annotations

import heapq
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402

L2 = 256 * 1024


def ascending_runs(a):
    """number of maximal strictly increasing runs of the sequence a"""
    if len(a) == 0:
        return 0
    return int(1 + np.count_nonzero(a[1:] < a[:-1]))


def lane_efficiency(work, lanes):
    """list scheduling: lanes take segments in anchor order (Open lanes.rs / out_tail_tour);
    returns ideal/makespan"""
    work = list(map(int, work))
    if not work:
        return 1.0
    heap = [0] * min(lanes, len(work))
    heapq.heapify(heap)
    for w in work:
        t = heapq.heappop(heap)
        heapq.heappush(heap, t + w)
    mk = max(heap)
    return (sum(work) / lanes) / mk if mk else 1.0


def segments(anchor_times, anchor_order_times, st, ln, n, lanes=(8, 12)):
    """anchor_times: sorted unique anchor times (must include 0).
    anchor_order_times: anchor times in the order lanes take them (anchor index order).
    Records are split at anchors. Returns stats."""
    a = np.unique(np.asarray(anchor_times, np.int64))
    assert a[0] == 0
    starts = set(st.tolist())
    extra = int(sum(1 for t in a.tolist() if t not in starts))
    # record starts after splitting at anchors
    allst = np.union1d(st, a)
    seg_of = np.searchsorted(a, allst, side="right") - 1
    rec_per_seg = np.bincount(seg_of, minlength=len(a))
    bytes_per_seg = np.diff(np.append(a, n))
    # work per segment in anchor index (lane-take) order
    order = np.searchsorted(a, np.asarray(anchor_order_times, np.int64))
    _, first = np.unique(order, return_index=True)
    order = order[np.sort(first)]
    work = rec_per_seg[order]
    out = dict(
        S=int(len(a)),
        extra_records=extra,
        rec_mean=float(rec_per_seg.mean()),
        rec_max=int(rec_per_seg.max()),
        rec_max_over_mean=float(rec_per_seg.max() / rec_per_seg.mean()),
        rec_min=int(rec_per_seg.min()),
        bytes_mean=float(bytes_per_seg.mean()),
        bytes_max_over_mean=float(bytes_per_seg.max() / bytes_per_seg.mean()),
    )
    for L in lanes:
        out[f"lane_eff_{L}"] = float(lane_efficiency(work, L))
    return out, a


def zseg(b, a, lvl, isa, sa64):
    """exact segment-local greedy LZ77: sources inside the phrase's own segment, phrases cut at anchors.
    a = sorted anchor times (segments [a_j, a_{j+1}))."""
    n = b.n
    ends = np.append(a[1:], n)
    z = 0
    copies = 0
    for lo, hi in zip(a.tolist(), ends.tolist()):
        if hi - lo == 1:
            z += 1
            continue
        rows = np.sort(isa[lo:hi])
        sub_sa = (sa64[rows] - lo).astype(np.uint32)
        sub_lcp = np.zeros(len(rows), np.uint32)
        if len(rows) > 1:
            sub_lcp[1:] = ct.rmq(lvl, rows[:-1] + 1, rows[1:]).astype(np.uint32)
        LPF, _, _ = ct.lpf(sub_sa, sub_lcp)
        s, l = ct.greedy(LPF)
        z += len(s)
        copies += int(np.count_nonzero(LPF[s] > 0))
    return z, copies


def run(bid, zks):
    t0 = time.time()
    b = B.load(bid)
    n, p = b.n, b.p
    isa = b.isa()
    psi = b.psi()
    sa64 = b.sa.astype(np.int64)
    st_runs, ln_runs, _ = b.runs()
    r = len(st_runs)
    mask = b.open_retained()
    m = int(mask.sum())
    head = np.zeros(n, bool)
    head[st_runs] = True

    # walk law: x_{t+1} = psi[x_t]
    walk_ok = bool((psi[isa] == isa[(np.arange(n) + 1) % n]).all())

    # LZ77 (exact greedy, nearest-in-rank maximal source)
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    z = len(st)
    lit = LPF[st] == 0
    x = isa[st]
    e = isa[st + ln - 1]
    xs = isa[(st + ln) % n]
    lemma_s = bool((psi[e] == xs).all() and (xs[:-1] == x[1:]).all() and xs[-1] == p)

    # discovery order = row order of start rows; text order = time order
    o = np.argsort(x, kind="stable")
    asc_rows = ascending_runs(st[o])
    # random baseline (expected (z+1)/2)
    # successor locality (i -> i+1 in text order)
    dr = np.abs(x[1:] - x[:-1])
    idx = np.empty(z, np.int64)
    idx[o] = np.arange(z)
    di = np.abs(idx[1:] - idx[:-1])

    res = dict(
        block=bid, split="fit" if bid in B.split()[0] else "held", n=n, r=r, m=m, z=z,
        literals=int(lit.sum()), walk_law=walk_ok, lemma_s=lemma_s,
        table_kib={str(w): z * w / 1024 for w in (8, 12, 16)},
        table_fits_l2={str(w): bool(z * w <= L2) for w in (8, 12, 16)},
        asc_runs_row_order=asc_rows, asc_runs_over_z=asc_rows / z,
        succ_row_dist_median_over_n=float(np.median(dr) / n),
        succ_row_dist_le={str(k): float(np.mean(dr <= k)) for k in (1, 16, 4096)},
        succ_idx_dist_le={str(k): float(np.mean(di <= k)) for k in (1, 4, 64, 2048)},
        succ_is_run_head=float(head[xs[:-1]].mean()),
        succ_is_retained=float(mask[xs[:-1]].mean()),
        start_is_run_head=float(head[x].mean()),
    )

    # anchor rules
    anchors = {}
    # (a) index arithmetic over records in row order, root = record 0 (time 0, row p)
    r0 = int(idx[0])
    for K in (16, 96, 256, 1024):
        k = (r0 + (np.arange(K, dtype=np.int64) * z) // K) % z
        order_t = st[o[k]]
        anchors[f"idx{K}"] = (np.sort(order_t), order_t)
    # (b) Open-style retained-row anchors: D-ranks (mark + i*m/K) mod m
    R = np.flatnonzero(mask)
    mark = int(np.searchsorted(R, p))
    assert R[mark] == p
    tret = np.sort(sa64[R])
    for K in (16, 96):
        k = (mark + (np.arange(K, dtype=np.int64) * m) // K) % m
        order_t = sa64[R[k]]
        anchors[f"ret{K}"] = (np.sort(order_t), order_t)
        # Open's own tour at this anchor rule: visits (retained times) per segment, lanes in anchor order
        a_ = np.sort(order_t)
        vis = np.bincount(np.searchsorted(a_, tret, side="right") - 1, minlength=len(a_))
        ordr = np.searchsorted(a_, order_t)
        res[f"open_visits_lane_eff_ret{K}"] = {str(L): float(lane_efficiency(vis[ordr], L)) for L in (8, 12)}
    # (c) F-bucket heads (rows C[c] of present bytes) plus the primary
    cnt = np.bincount(b.L, minlength=256)
    C = np.concatenate(([0], np.cumsum(cnt)))[:256]
    heads = C[cnt > 0]
    order_t = np.concatenate(([0], sa64[heads]))
    anchors["bucket"] = (np.sort(order_t), order_t)
    res["sigma"] = int((cnt > 0).sum())
    res["bucket_heads_at_record_start"] = float(np.isin(sa64[heads], st).mean())
    # (d) primary only
    anchors["p"] = (np.array([0]), np.array([0]))

    rle_s, _ = ct.rle1_patterns(b.T)
    seg = {}
    cuts = {}
    for name, (sorted_t, order_t) in anchors.items():
        stats, a = segments(sorted_t, order_t, st, ln, n)
        # RLE1 patterns split by an anchor
        if len(rle_s):
            j = np.searchsorted(a, rle_s, side="right")
            nxt = np.append(a, n + 10)[j]
            stats["rle1_split"] = int(np.count_nonzero(nxt <= rle_s + 4))
        else:
            stats["rle1_split"] = 0
        # sources across segments (copies only)
        cp = np.flatnonzero(~lit)
        sg_t = np.searchsorted(a, st[cp], side="right")
        sg_s = np.searchsorted(a, SRC[st[cp]], side="right")
        same = sg_t == sg_s
        stats["copies_src_same_seg"] = float(same.mean())
        stats["copied_bytes_src_same_seg"] = float(ln[cp][same].sum() / ln[cp].sum())
        # greedy parse with forced cuts at the anchors, sources anywhere earlier (global LPF capped at the
        # next anchor): lanes that start a greedy parse at their anchor; proved z_forced <= z + #anchors
        nxt = np.append(a[1:], n)[np.searchsorted(a, np.arange(n), side="right") - 1]
        capped = np.minimum(LPF, nxt - np.arange(n))
        zf = 0
        for lo, hi in zip(a.tolist(), np.append(a[1:], n).tolist()):
            s_, _ = ct.greedy(capped[lo:hi])
            zf += len(s_)
        stats["z_forced"] = int(zf)
        stats["z_forced_minus_z"] = int(zf - z)
        seg[name] = stats
        cuts[name] = a
    res["segments"] = seg

    # exact segment-local LZ77 (index-arithmetic anchors); K=1 (p only) must reproduce z
    if zks:
        lvl = ct.sparse_table(b.lcp.astype(np.int32))
        zs = {}
        for K in zks:
            a = cuts["p"] if K == 1 else cuts[f"idx{K}"]
            zz, cc = zseg(b, a, lvl, isa, sa64)
            zs[str(K)] = dict(z_seg=zz, copies=cc, over_z=zz / z)
        res["zseg"] = zs
        del lvl
    res["seconds"] = round(time.time() - t0, 1)
    return res


def main(argv):
    zks = []
    if argv and argv[0] == "--zseg":
        zks = [int(k) for k in argv[1].split(",")]
        argv = argv[2:]
    for bid in map(int, argv):
        res = run(bid, zks)
        print(json.dumps(res), flush=True)
        print(f"block {bid} done in {res['seconds']} s", file=sys.stderr, flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
