"""Lane model for the forward interval tower: event forest from ftower.tower (parent ids, created in DFS order so
parent id < child id).  K lanes; each round each lane executes one ready event.  Policies:
  seg_row : no stealing; a lane owns one segment tree (DFS), takes the next segment in row order when empty
  seg_tall: no stealing; segments taken longest-work-first (LPT by event count: an oracle order, not implementable)
  greedy  : ideal stealing, ready events taken critical-path-first (upper bound for stealing)
Round cost max(Lat, b*c) for b busy lanes; reports effective ns per event for (c, Lat) pairs.
usage: python3 ftlanes.py ID ..."""
import heapq, json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
import blocks as B
import fsim, ftower

K = 8
CL = [(1.5, 7.3), (2.5, 7.3), (2.5, 10.0), (3.5, 10.0)]


def profile_cost(busy_counts):
    bc = np.asarray(busy_counts, np.float64)
    return {f"c{c}_L{l}": float(np.maximum(l, bc * c).sum()) for c, l in CL}


def run(i):
    b = B.load(i); T = fsim.piece_table(b)
    bands, cnt, seg_work = ftower.tower(b, T)
    par = ftower.tower.ev_parent; E = len(par)
    roots = np.flatnonzero(par < 0)
    depth = np.zeros(E, np.int64)
    for e in range(E):
        if par[e] >= 0: depth[e] = depth[par[e]] + 1
    height = np.zeros(E, np.int64)
    for e in range(E - 1, -1, -1):
        if par[e] >= 0 and height[e] + 1 > height[par[e]]: height[par[e]] = height[e] + 1
    root_of = np.empty(E, np.int64)
    for e in range(E):
        root_of[e] = e if par[e] < 0 else root_of[par[e]]
    seg_events = np.bincount(np.searchsorted(roots, root_of), minlength=len(roots))
    crit = height[roots] + 1
    out = dict(block=i, events=E, segments=len(roots), max_crit=int(crit.max()), max_seg_events=int(seg_events.max()), ideal_rounds=-(-E // K))
    # children lists
    kids = [[] for _ in range(E)]
    for e in range(E):
        if par[e] >= 0: kids[par[e]].append(e)
    # seg policies (lane runs its segment as DFS, one event per round): busy profile = list scheduling of seg_events
    for tag, order in (("seg_row", np.arange(len(roots))), ("seg_tall", np.argsort(-seg_events, kind="stable"))):
        heap = [0] * K; heapq.heapify(heap); ends = []
        for wk in seg_events[order].tolist():
            t = heapq.heappop(heap); heapq.heappush(heap, t + wk)
        lane_end = sorted(heap); busy = []; prev = 0
        for j, e in enumerate(lane_end):
            busy += [K - j] * (e - prev); prev = e
        pc = profile_cost(busy)
        out[f"{tag}_rounds"] = int(lane_end[-1])
        for k, v in pc.items(): out[f"{tag}_{k}_ns_per_ev"] = round(v / E, 3)
    # greedy critical-path-first
    ready = [(-height[r], r) for r in roots.tolist()]; heapq.heapify(ready); busy = []
    while ready:
        take = [heapq.heappop(ready) for _ in range(min(K, len(ready)))]
        busy.append(len(take))
        for _, e in take:
            for c in kids[e]: heapq.heappush(ready, (-height[c], c))
    pc = profile_cost(busy)
    out["greedy_rounds"] = len(busy)
    for k, v in pc.items(): out[f"greedy_{k}_ns_per_ev"] = round(v / E, 3)
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
