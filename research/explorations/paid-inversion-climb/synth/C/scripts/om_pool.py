#!/usr/bin/env python3
"""Witness 1 for synth/INV1/output-memory.md: the job order of the direct route's pool, shipped and role-sticky.

MODEL, not measurement (evidence class UNKNOWN for anything timed). It replays `placed/contiguous.rs`'s Pool
(`take`, `worker`; pin 10ffe9de12b6, /home/user/scratch/pic/base/src/placed/contiguous.rs:300-363) on Wikidata
x4 (4 copies of the 431 x1 blocks of research/cost-map/results/block-costs.tsv; 233 Open + 198 runts each) with
ten workers and the shipped window (4 a worker = 40), under job-take policies:

  shipped     a ready Finish at `front` takes precedence; else a Plan if next - front < window; else wait
  sticky:R    each worker keeps a mode. Finish mode: take the ready Finish at front, else switch to Plan.
              Plan mode: take a Plan unless at least R Finishes are ready in a row from front (then switch
              to Finish), or the window is full (then a ready Finish, else wait).
  split:E     workers 0..E-1 only finish (they plan only when the window is empty of ready Finishes and
              no Plan is pending?  no: they wait), workers E..9 only plan (L189's fixed split, for contrast)
  affine:E[:R[:W]] E finisher identities take a ready Finish, else a fallback Plan; the other workers plan,
              and finish only when the window is full, or when at least R (0 = never) Finishes are ready in a
              row from front; W is the in-flight window (default 40). The candidate's schedule.
  lazy        Plans take precedence; a Finish only when the window is full (a batch-phase contrast)

Job durations are x1 CPU us per block on the 10t_direct route: each stage's per-block shape is the VM
per-block median (results/stage-times-vm.tsv), scaled so that the 233 Open blocks sum to the 0.5.35 direct
stage table (synth/tools.py STAGE_MS: Plan = huffman+mtf+pass1+arena+eliminate+seal+wire+chase, Finish =
spell+check). Runts keep their VM shape at the Open blocks' scale factors. Lock and wake-up costs are 0.

It prints per policy: makespan, idle share, own-worker finishes, role switches and cold Plans (a Plan whose
worker did any Finish since its previous Plan), the pending (planned, unfinished) Buffer count over time, and
the Plan-to-Plan interval of a worker (the scratch reuse interval). It writes out/om_pool-<policy, : as _>.npz with
every job (worker, kind, block, t0, t1, buffer id) for om_cache.py, and out/om_pool-<policy>-late.npz with
the same jobs under LateBuffer (the Buffer popped from the LIFO free list at the Plan's chase start).

Usage (repository root):
  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om_pool.py [--policies shipped,sticky:3,...]
  OM_REGIME=heldout python3 -I .../om_pool.py      # the held-out shape (writes om_pool-h-*.npz, om_pool-h.json)
"""
import csv
import heapq
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, *[".."] * 6))
RES = os.path.join(REPO, "research/cost-map/results")
OUT = os.path.join(HERE, "out")
WORKERS, WINDOW, COPIES = 10, 40, 4

# 0.5.35 direct-route stage table, x1 CPU ms over the 233 Open blocks (synth/tools.py STAGE_MS / prices.md)
DIRECT = dict(huffman=41.586, mtf=32.537, pass1=34.534, induction=9.819 + 32.666 + 10.766, wiring=13.312,
              chase=42.644, finish=127.829)
VMCOL = dict(huffman="huffman_scan_med_us", mtf="mtf_rle2_med_us", pass1="pass1_med_us",
             induction="induction_med_us", wiring="wiring_med_us", chase="chase_or_walk_med_us")


# Held-out regime (OM_REGIME=heldout): the distinct-prefix shape, m/n 0.2247 against x1's 0.1267 (4.45 B a
# visit against 7.89). Counts proportional to m (codes, links, ranks, word tape, bands, pages) scale by the m
# ratio 1.773; symbols and run records by 1.3 (assumed); Plan stages by their dependence on m (huffman, mtf,
# pass1 1.3; induction 1.5; wiring, chase 1.773); Finish by 1.3 (first touch and CRC are per byte, spelling
# per code). An assumed shape, not a capture: used only as a sensitivity of the job-order effect.
REGIME = os.environ.get("OM_REGIME", "x1")
MR = 0.2247 / (26_567_581 / 209_697_662)
HSCALE = dict(huffman=1.3, mtf=1.3, pass1=1.3, induction=1.5, wiring=MR, chase=MR, finish=1.3)
HCOUNT = dict(huff_syms=1.3, mtf_runs=1.3, m=MR, strips=1.3, init_nodes=1.3, put_bytes=MR, bands=MR,
              bands_long=MR, num_pages=MR)
TAG = "" if REGIME == "x1" else "h-"


def blocks():
    cost = list(csv.DictReader(open(os.path.join(RES, "block-costs.tsv")), delimiter="\t"))
    vm = {r["block"]: r for r in csv.DictReader(open(os.path.join(RES, "stage-times-vm.tsv")), delimiter="\t")}
    op = [r for r in cost if r["is_open"] == "1"]
    scale = {}
    for st, col in VMCOL.items():
        scale[st] = DIRECT[st] * 1e3 / sum(float(vm[r["block"]][col]) for r in op)      # us x1 / VM us
    fin_vm = lambda r: float(vm[r["block"]]["spelling_med_us"]) + float(vm[r["block"]]["crc_med_us"]) + \
        float(vm[r["block"]]["rle1_med_us"])
    scale["finish"] = DIRECT["finish"] * 1e3 / sum(fin_vm(r) for r in op)
    hs = HSCALE if REGIME == "heldout" else {}
    B = []
    for r in cost:
        v = vm[r["block"]]
        P = sum(float(v[col]) * scale[st] * hs.get(st, 1.0) for st, col in VMCOL.items())
        F = fin_vm(r) * scale["finish"] * hs.get("finish", 1.0)
        g = {k: float(r[k]) for k in ("n", "out_bytes", "huff_syms", "mtf_runs", "m", "strips", "init_nodes",
                                       "put_bytes", "bands", "bands_long", "num_pages")}
        if REGIME == "heldout" and r["is_open"] == "1":
            for k, f in HCOUNT.items():
                g[k] *= f
        g.update(P=max(P, 1.0), F=max(F, 1.0), open=r["is_open"] == "1", idx=int(r["block"]))
        B.append(g)
    return B, scale


def footprint(g):
    """bytes a Plan writes first in the worker's own scratch (S), in the Buffer that crosses to the Finish (B),
    read from the compressed input (I), and the output (O). code.md section 7; block-costs.tsv counts."""
    if not g["open"]:
        return dict(S=g["huff_syms"] + 2 * g["mtf_runs"] + 64, B=64, I=max(64, 0.4748 * g["huff_syms"]),
                    O=g["out_bytes"])
    edges = max(4 * g["m"], 16 * g["strips"] + 16 * g["init_nodes"])
    S = g["huff_syms"] + 2 * g["mtf_runs"] + 2 * g["m"] + g["put_bytes"] + edges + 8 * g["bands"]
    Bb = 512 * g["num_pages"] + 17 * g["bands"] + 80 * g["bands_long"]
    return dict(S=S, B=Bb, I=0.4748 * g["huff_syms"], O=g["out_bytes"])


class Pool:
    def __init__(self, seq, policy):
        self.seq, self.policy = seq, policy
        self.N = len(seq)
        self.next = self.front = 0
        self.ready = [False] * self.N        # planned, Buffer pending
        self.buf_of = [None] * self.N
        self.free = []                       # LIFO of Buffer ids
        self.nbuf = 0
        self.mode = ["P"] * WORKERS
        kind, _, arg = policy.partition(":")
        a = [int(x) for x in arg.split(":")] if arg else [0]
        self.kind, self.arg = kind, a[0]
        self.help = a[1] if len(a) > 1 else 0      # affine: planners help when >= help Finishes are ready
        self.window = a[2] if len(a) > 2 and a[2] else WINDOW   # affine: in-flight window (shipped 40)

    def ready_run(self):
        k, i = 0, self.front
        while i < self.N and self.ready[i]:
            k += 1
            i += 1
        return k

    def can_plan(self):
        return self.next < self.N and self.next - self.front < self.window

    def take_finish(self):
        i = self.front
        self.front += 1
        self.ready[i] = False
        return ("F", i, self.buf_of[i])

    def take_plan(self):
        i = self.next
        self.next += 1
        b = self.free.pop() if self.free else self.new_buf()
        self.buf_of[i] = b
        return ("P", i, b)

    def new_buf(self):
        self.nbuf += 1
        return self.nbuf - 1

    def take(self, w):
        fr = self.front < self.N and self.ready[self.front]
        k = self.kind
        if k == "shipped":
            if fr:
                return self.take_finish()
            if self.can_plan():
                return self.take_plan()
            return None
        if k == "sticky":
            if self.mode[w] == "F":
                if fr:
                    return self.take_finish()
                self.mode[w] = "P"
                return self.take_plan() if self.can_plan() else None
            if fr and self.ready_run() >= self.arg:
                self.mode[w] = "F"
                return self.take_finish()
            if self.can_plan():
                return self.take_plan()
            if fr:
                self.mode[w] = "F"
                return self.take_finish()
            return None
        if k == "split":
            if w < self.arg:
                return self.take_finish() if fr else None
            if self.can_plan():
                return self.take_plan()
            return self.take_finish() if fr else None
        if k == "affine":
            # E finisher identities (workers 0..E-1): a ready Finish, else a fallback Plan (cold scratch);
            # planners (E..9): a Plan, else (window full) a ready Finish, else wait
            if w < self.arg:
                if fr:
                    return self.take_finish()
                return self.take_plan() if self.can_plan() else None
            if fr and self.help and self.ready_run() >= self.help:
                return self.take_finish()
            if self.can_plan():
                return self.take_plan()
            return self.take_finish() if fr else None
        if k == "lazy":
            if self.can_plan():
                return self.take_plan()
            return self.take_finish() if fr else None
        raise ValueError(k)


def simulate(B, policy, copies=COPIES):
    seq = [g for _ in range(copies) for g in B]
    pool = Pool(seq, policy)
    t = 0.0
    events = []          # (t_end, worker, job)
    waiting = list(range(WORKERS))
    jobs = []            # worker, kind(0 plan,1 finish), block, t0, t1, buf
    busy = 0.0

    def dispatch(now):
        nonlocal busy
        still = []
        for w in waiting:
            j = pool.take(w)
            if j is None:
                still.append(w)
                continue
            kind, i, b = j
            d = seq[i]["P"] if kind == "P" else seq[i]["F"]
            heapq.heappush(events, (now + d, w, j))
            jobs.append((w, 0 if kind == "P" else 1, i, now, now + d, b))
            busy += d
        waiting[:] = still

    dispatch(0.0)
    while events:
        t, w, (kind, i, b) = heapq.heappop(events)
        if kind == "P":
            pool.ready[i] = True
        else:
            pool.free.append(b)
        done = [w]
        # drain all events at the same instant first (notify_all after each state change)
        while events and events[0][0] == t:
            t2, w2, (k2, i2, b2) = heapq.heappop(events)
            if k2 == "P":
                pool.ready[i2] = True
            else:
                pool.free.append(b2)
            done.append(w2)
        # the running worker re-takes before woken waiters do (it holds no futex wait); shipped
        # contiguous.rs: the planner stores its plan, notifies, and calls take() at once
        waiting[:0] = done
        dispatch(t)
    assert pool.front == pool.N, (policy, pool.front, pool.N)
    J = np.array([(a, b_, c, d, e, f) for a, b_, c, d, e, f in jobs],
                 dtype=[("w", "i4"), ("kind", "i1"), ("blk", "i4"), ("t0", "f8"), ("t1", "f8"), ("buf", "i4")])
    return J, t, busy, pool.nbuf


def late_bind(J, frac=0.8):
    """LateBuffer: re-assign Buffers as if each Plan popped the free list at its chase start
    (t0 + frac (t1 - t0), where the page tape is first written) instead of at take(). LIFO, as shipped.
    Exactness does not depend on which free Buffer a block gets (Plan resets the Program it is given)."""
    ev = []
    for k, j in enumerate(J):
        if j["kind"] == 0:
            ev.append((j["t0"] + frac * (j["t1"] - j["t0"]), 1, k))
        else:
            ev.append((j["t1"], 0, k))           # a Finish frees its Buffer at its end; frees sort first
    ev.sort()
    fin_of = {int(j["blk"]): k for k, j in enumerate(J) if j["kind"] == 1}
    J2 = J.copy()
    free, nbuf, buf_of = [], 0, {}
    for t, typ, k in ev:
        blk = int(J[k]["blk"])
        if typ == 1:
            b = free.pop() if free else nbuf
            if b == nbuf:
                nbuf += 1
            buf_of[blk] = b
            J2[k]["buf"] = b
            J2[fin_of[blk]]["buf"] = b
        else:
            free.append(buf_of[blk])
    return J2, nbuf


def stats(J, makespan, busy, nbuf, seq):
    out = dict(makespan_ms=round(makespan / 1e3, 3), busy_ms=round(busy / 1e3, 3),
               idle_share=round(1 - busy / (WORKERS * makespan), 4), buffers=nbuf)
    planner = {}
    for j in J[J["kind"] == 0]:
        planner[j["blk"]] = j["w"]
    fin = J[J["kind"] == 1]
    opn = np.array([seq[b]["open"] for b in fin["blk"]])
    own = np.array([planner[b] == w for b, w in zip(fin["blk"], fin["w"])])
    out["own_finish_open"] = int(own[opn].sum())
    out["finishes_open"] = int(opn.sum())
    # per worker sequences: cold Plans (any Finish since the worker's previous Plan), Plan-to-Plan intervals
    cold = warm = 0
    gaps, fin_between = [], []
    switches = 0
    for w in range(WORKERS):
        Jw = np.sort(J[J["w"] == w], order="t0")
        last_plan_end = None
        saw_finish = False
        fbytes = 0.0
        prev_kind = None
        for j in Jw:
            if prev_kind is not None and j["kind"] != prev_kind:
                switches += 1
            prev_kind = j["kind"]
            if j["kind"] == 0:
                if seq[j["blk"]]["open"]:
                    if last_plan_end is not None:
                        gaps.append(j["t0"] - last_plan_end)
                        fin_between.append(fbytes)
                    if last_plan_end is None or saw_finish:
                        cold += 1
                    else:
                        warm += 1
                    last_plan_end = j["t1"]
                    saw_finish = False
                    fbytes = 0.0
            else:
                if seq[j["blk"]]["open"]:
                    saw_finish = True
                    fbytes += seq[j["blk"]]["out_bytes"]
    gaps = np.array(gaps)
    out.update(cold_plans_open=cold, warm_plans_open=warm, kind_switches=switches,
               plan_gap_us_mean=round(float(gaps.mean()), 1), plan_gap_us_p50=round(float(np.median(gaps)), 1),
               plan_gap_us_p90=round(float(np.percentile(gaps, 90)), 1),
               own_finish_bytes_between_plans_KB_mean=round(float(np.mean(fin_between)) / 1e3, 1))
    # pending Buffers over time (planned and not yet finished), time-weighted
    ev = []
    for j in J:
        if j["kind"] == 0:
            ev.append((j["t1"], +1))
        else:
            ev.append((j["t0"], -1))
    ev.sort()
    cur, last, acc, mx = 0, 0.0, 0.0, 0
    hist = {}
    for t, d in ev:
        hist[cur] = hist.get(cur, 0.0) + (t - last)
        acc += cur * (t - last)
        last = t
        cur += d
        mx = max(mx, cur)
    out.update(pending_mean=round(acc / last, 2), pending_max=mx,
               pending_p90=int(min(k for k in sorted(hist) if sum(v for kk, v in hist.items() if kk <= k)
                                   >= 0.9 * last)))
    # finish wait: time a planned Open block waits before its Finish starts (tape residency interval)
    pend_end = {j["blk"]: j["t1"] for j in J[J["kind"] == 0]}
    waits = np.array([j["t0"] - pend_end[j["blk"]] for j in fin if seq[j["blk"]]["open"]])
    out.update(finish_wait_us_mean=round(float(waits.mean()), 1), finish_wait_us_p90=round(float(np.percentile(waits, 90)), 1))
    return out


def main():
    pols = "shipped,sticky:3,split:4,affine:3,affine:4,affine:5,affine:4:0:16,affine:4:0:24,affine:4:6,affine:3:6,lazy"
    if "--policies" in sys.argv:
        pols = sys.argv[sys.argv.index("--policies") + 1]
    B, scale = blocks()
    seq = [g for _ in range(COPIES) for g in B]
    os.makedirs(OUT, exist_ok=True)
    res = dict(scale_us_per_vm_us={k: round(v, 4) for k, v in scale.items()},
               mean_open_P_us=round(np.mean([g["P"] for g in B if g["open"]]), 1),
               mean_open_F_us=round(np.mean([g["F"] for g in B if g["open"]]), 1),
               footprint_mean_open_KB={k: round(np.mean([footprint(g)[k] for g in B if g["open"]]) / 1e3, 1)
                                       for k in ("S", "B", "I", "O")},
               policies={})
    for p in pols.split(","):
        J, mk, busy, nbuf = simulate(B, p)
        s = stats(J, mk, busy, nbuf, seq)
        res["policies"][p] = s
        np.savez_compressed(os.path.join(OUT, f"om_pool-{TAG}{p.replace(':', '_')}.npz"), jobs=J)
        J2, nb2 = late_bind(J)
        s["late_bind_buffers"] = nb2
        np.savez_compressed(os.path.join(OUT, f"om_pool-{TAG}{p.replace(':', '_')}-late.npz"), jobs=J2)
        print(p, json.dumps(s), flush=True)
    with open(os.path.join(OUT, f"om_pool{'-h' if TAG else ''}.json"), "w") as f:
        json.dump(res, f, indent=1)
    print(json.dumps({k: v for k, v in res.items() if k != "policies"}, indent=1))


if __name__ == "__main__":
    main()
