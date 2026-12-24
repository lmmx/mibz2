"""Chunked lanes (counting + a round-cost model).  A non-literal segment is cut every H rows (relative to the
segment start) into independent lane tasks.  A band that straddles a cut is split into parts, each simulated in
full (same itinerary, same super-step count s): extra bands = parts - 1, extra super-steps = (parts - 1) * s.
Schedule: K lanes, list scheduling in row order.  Round model: a round in which b lanes are busy costs
max(Lat, b * c) ns (Lat = single-lane latency of one super-step, c = per-super-step throughput price), so
the effective ns per super-step is sum(rounds) / super-steps.  Reported for Lat in {6, 9} ns, c = 3.19 ns.
usage: python3 lanes2.py ID ...
"""
import heapq
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
import blocks as B  # noqa: E402
import fsim  # noqa: E402

C_TP = 3.19


def band_table(b):
    T = fsim.piece_table(b); S = fsim.simulate(b, T)
    pidx = T["pidx"]; first = T["first"]; lastp = T["lastp"]; pfrag = T["pfrag"]
    src, bos = S["step_src"], S["band_of_step"]
    rig = (lastp == first)[pfrag[src]]
    endb = np.append(bos[1:] != bos[:-1], True)
    nb = len(S["bands"])
    ssb = np.bincount(bos[(~rig) | endb], minlength=nb)
    R = T["R"]; rowsR = np.flatnonzero(R)
    prevR = np.concatenate(([False], R[:-1]))
    seg_start = R & (~prevR | np.concatenate(([True], pidx[1:] != pidx[:-1])))
    segs = np.flatnonzero(seg_start)
    brow = rowsR[np.array([bd[0] for bd in S["bands"]])]
    h = np.array([bd[1] for bd in S["bands"]])
    w = np.array([len(bd[3]) for bd in S["bands"]])
    sid = np.searchsorted(segs, brow, side="right") - 1
    off = brow - segs[sid]
    nl = w > 1
    return dict(sid=sid[nl], off=off[nl], h=h[nl], ss=ssb[nl], nsegs=len(segs))


def make_tasks(bt, H):
    sid, off, h, ss = bt["sid"], bt["off"], bt["h"], bt["ss"]
    if H is None:
        key = sid
        parts = np.ones(len(h), np.int64)
    else:
        c0 = off // H; c1 = (off + h - 1) // H
        parts = c1 - c0 + 1
        # each part belongs to chunk c0..c1 of its segment: work per (segment, chunk)
        rep = np.repeat(np.arange(len(h)), parts)
        chunk = np.repeat(c0, parts) + (np.arange(parts.sum()) - np.repeat(np.cumsum(parts) - parts, parts))
        key = sid[rep] * 1_000_000 + chunk
        sswork = ss[rep]
        uk, inv = np.unique(key, return_inverse=True)
        work = np.bincount(inv, weights=sswork).astype(np.int64)
        return work, int((parts - 1).sum()), int(((parts - 1) * ss).sum())
    uk, inv = np.unique(key, return_inverse=True)
    work = np.bincount(inv, weights=ss).astype(np.int64)
    return work, 0, 0


def rounds_cost(work, K, lat):
    # list scheduling in task order; lane busy intervals -> busy-count profile
    heap = [(0, k) for k in range(K)]
    heapq.heapify(heap)
    ends = []
    for wk in work.tolist():
        t, k = heapq.heappop(heap); heapq.heappush(heap, (t + wk, k)); ends.append(t + wk)
    lane_end = sorted(t for t, k in heap)
    # busy(t) = number of lanes whose final end > t (all lanes busy until their own end; tasks are back-to-back)
    tot = 0.0; prev = 0
    for j, e in enumerate(lane_end):
        busy = K - j
        tot += (e - prev) * max(lat, busy * C_TP); prev = e
    return tot, lane_end[-1]


def run(i):
    b = B.load(i)
    bt = band_table(b)
    tot_ss = int(bt["ss"].sum())
    out = dict(block=i, nonlit_bands=int(len(bt["h"])), super_steps=tot_ss)
    for H in (None, 64, 32, 16, 8, 4):
        work, xb, xs = make_tasks(bt, H)
        tag = "seg" if H is None else f"H{H}"
        out[f"{tag}_tasks"] = int(len(work)); out[f"{tag}_extra_bands"] = xb; out[f"{tag}_extra_ss"] = xs
        out[f"{tag}_longest"] = int(work.max())
        for lat in (6.0, 9.0):
            cost, mk = rounds_cost(work, 8, lat)
            out[f"{tag}_K8_lat{int(lat)}_ns_per_ss"] = round(cost / tot_ss, 3)      # per ORIGINAL super-step
        out[f"{tag}_K8_util"] = round((tot_ss + xs) / (8 * rounds_cost(work, 8, 6.0)[1]), 4)
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
