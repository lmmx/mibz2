"""Lane-schedule model for the forward simulation (counting only): K lanes take non-literal segments (tasks) in row
order; a task's work = its bands' super-steps, executed serially (the next band start inside a segment is known only
when the previous band ends).  Each round advances every busy lane by one super-step.  Reports makespan (rounds),
idle lane-rounds and the share of rounds with fewer than K busy lanes, per block, for K = 8, 12, 16.
Also the 'longest band' share: rounds forced by the single longest serial task.
usage: python3 lanes.py ID ...
"""
import heapq
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
import blocks as B  # noqa: E402
import fsim  # noqa: E402


def tasks_of(b):
    T = fsim.piece_table(b); S = fsim.simulate(b, T)
    pidx = T["pidx"]; first = T["first"]; lastp = T["lastp"]; pfrag = T["pfrag"]; ptype = T["ptype"]
    src, bos = S["step_src"], S["step_band"] if "step_band" in S else S["band_of_step"]
    rigid_f = lastp == first
    rig = rigid_f[pfrag[src]]
    endb = np.append(bos[1:] != bos[:-1], True)
    ss = (~rig) | endb
    nb = len(S["bands"])
    ssb = np.bincount(bos[ss], minlength=nb)            # super-steps per band
    R = T["R"]; rowsR = np.flatnonzero(R)
    prevR = np.concatenate(([False], R[:-1]))
    seg_start = R & (~prevR | np.concatenate(([True], pidx[1:] != pidx[:-1])))
    segs = np.flatnonzero(seg_start)
    brow = rowsR[np.array([bd[0] for bd in S["bands"]])]
    w = np.array([len(bd[3]) for bd in S["bands"]])
    sid = np.searchsorted(segs, brow, side="right") - 1
    work = np.bincount(sid[w > 1], weights=ssb[w > 1], minlength=len(segs))
    nl = np.bincount(sid[w > 1], minlength=len(segs)) > 0
    return work[nl].astype(np.int64)        # tasks in row order


def schedule(work, K):
    heap = [0] * K           # lane free times
    heapq.heapify(heap)
    for wk in work.tolist():
        t = heapq.heappop(heap); heapq.heappush(heap, t + wk)
    mk = max(heap)
    return mk


def run(i):
    b = B.load(i)
    work = tasks_of(b)
    tot = int(work.sum())
    out = dict(block=i, tasks=len(work), super_steps=tot, longest_task=int(work.max()))
    for K in (8, 12, 16):
        mk = schedule(work, K)
        out[f"K{K}_makespan"] = int(mk); out[f"K{K}_ideal"] = -(-tot // K)
        out[f"K{K}_util"] = round(tot / (K * mk), 4)
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
