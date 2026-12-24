#!/usr/bin/env python3
"""Checker witness for om-late-buffer (synth/INV1/output-memory.md section 2.2, OM2 LateBuffer alone).

MODEL, not measurement: every traffic number here is a model output (evidence class UNKNOWN as a time).
Build-free; Python 3 + numpy. Pins: decoder 10ffe9de12b6 (/home/user/scratch/pic/base/src), per-block inputs
research/cost-map/results/block-costs.tsv and stage-times-vm.tsv, the inventor's scripts om_pool.py,
om_cache.py, l3evict_sim.py (imported unchanged; nothing of theirs is written).

Sections (run all, or name them: python3 -I omlb_check.py A B C D E F):
  A  reproduce the inventor's counts and prices with the inventor's own code (QLRU at 1.2/1.25 and QLRU-A at
     1.25, shipped and shipped-late; LateBuffer on #3940 at kappa_cal x 0.873), and recompute om_price's
     interpolation from the committed out/om_cache-arms-*.json
  B  independent pool replay (own code from placed/contiguous.rs:309-365) and own LateBuffer rebinding with a
     per-block chase start (from each block's own stage shape), stale and corrected chase
  C  independent shared-L3 model: own stream (stage-placed scratch with the main re-reads; the dictionary held
     BY SWAP as program.rs:84-88 does, written at seal into the decoder's own vectors) and a fully associative
     LRU of 20 MiB (1/8 scale, as the inventor's); also the inventor's own stream in this cache, and this
     stream in the inventor's QLRU-A cache class
  D  per-core L2 (256 KiB) residency: late-bound tape lines that the RFO finds in another core's L2
  E  pricing (inventor's linear pool price; the CPI-only pool; the measured capacity-traffic price)
  F  Buffer-state exactness: every sequence of plan paths on one recycled Buffer (length <= 4) under five
     placements of the per-use resets; Buffer::finish's dispatch against the path the plan intended
Output: out/omlb_check.json and out/omlb_check.txt.
"""
import csv
import heapq
import itertools
import json
import os
import sys
import time
from collections import OrderedDict

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
REPO = os.path.abspath(os.path.join(HERE, *[".."] * 6))
RES = os.path.join(REPO, "research/cost-map/results")
OUT = os.path.join(HERE, "out")
JSON_OUT = os.path.join(OUT, "omlb_check.json")
TXT_OUT = os.path.join(OUT, "omlb_check.txt")

WORKERS, WINDOW, COPIES = 10, 40, 4
UNIT = 512                      # bytes per scaled line (64 B x 8), as l3evict_sim SCALE 8
L3_LINES = 20 * 2 ** 20 // UNIT  # 40,960 scaled lines = 20 MiB
L2_LINES = 256 * 1024 // UNIT    # 512 scaled lines = 256 KiB
MEAS_R = 1282.2                  # in-situ induced KB read a block (l3evict_imc.json)
POOL = 25.96                     # route excess, direct - stream, ms x1 (E1; prices.md)
POOL_CPI = 19.13                 # its CPI-type part (b-seed-sys-output-l3-evict--1--check.md s4.1)
POOL_CPI_NOWIRE = 12.10          # CPI-type part without wiring (same, s4.1)
INDUCED_BB, TOTAL_BB = 2.709, 4.121
CAP_PRICE = (1.8, 4.05, 9.0)     # ms x1 per B/B of capacity traffic, measured in situ (same, s4.4)
BAR = 10.58

# 0.5.35 direct stage table (x1 ms over the 233 Open blocks), per-block shape from the VM medians
DIRECT = dict(huffman=41.586, mtf=32.537, pass1=34.534, induction=9.819 + 32.666 + 10.766, wiring=13.312,
              chase=42.644, finish=127.829)
VMCOL = dict(huffman="huffman_scan_med_us", mtf="mtf_rle2_med_us", pass1="pass1_med_us",
             induction="induction_med_us", wiring="wiring_med_us", chase="chase_or_walk_med_us")
STAGES = ("huffman", "mtf", "pass1", "induction", "wiring", "chase")

LOG = []


def save(res, sec):
    """merge one section into the JSON under a lock (sections may run in separate processes)"""
    import fcntl
    with open(JSON_OUT + ".lock", "w") as lk:
        fcntl.flock(lk, fcntl.LOCK_EX)
        cur = json.load(open(JSON_OUT)) if os.path.exists(JSON_OUT) else {}
        cur[sec] = res[sec]
        tmp = JSON_OUT + ".tmp"
        json.dump(cur, open(tmp, "w"), indent=1)
        os.replace(tmp, JSON_OUT)
        res.update(cur)


def say(*a):
    s = " ".join(str(x) for x in a)
    print(s, flush=True)
    LOG.append(s)


# ----------------------------------------------------------------------------------------------- B: blocks
def load_blocks(chase_ms=DIRECT["chase"]):
    """Per-block stage durations (x1 us) scaled so the 233 Open blocks sum to the direct table; own code."""
    cost = list(csv.DictReader(open(os.path.join(RES, "block-costs.tsv")), delimiter="\t"))
    vm = {r["block"]: r for r in csv.DictReader(open(os.path.join(RES, "stage-times-vm.tsv")), delimiter="\t")}
    op = [r for r in cost if r["is_open"] == "1"]
    tgt = dict(DIRECT, chase=chase_ms)
    sc = {st: tgt[st] * 1e3 / sum(float(vm[r["block"]][VMCOL[st]]) for r in op) for st in STAGES}
    fin = lambda r: sum(float(vm[r["block"]][c]) for c in ("spelling_med_us", "crc_med_us", "rle1_med_us"))
    sc_f = tgt["finish"] * 1e3 / sum(fin(r) for r in op)
    out = []
    for r in cost:
        v = vm[r["block"]]
        st = [float(v[VMCOL[s]]) * sc[s] for s in STAGES]
        P = max(sum(st), 1.0)
        g = {k: float(r[k]) for k in ("n", "out_bytes", "huff_syms", "mtf_runs", "m", "strips", "init_nodes",
                                       "put_bytes", "bands", "bands_long", "num_pages")}
        g.update(open=r["is_open"] == "1", P=P, F=max(fin(r) * sc_f, 1.0), stage_us=st, idx=int(r["block"]))
        out.append(g)
    return out


def replay(blocks, completing_first=True):
    """The shipped pool (contiguous.rs:309-337 take; :347-365 worker) on x4 with ten workers, window 40.
    Returns jobs: list of (worker, kind 0 plan / 1 finish, seq index, t0, t1)."""
    seq = [g for _ in range(COPIES) for g in blocks]
    N = len(seq)
    st = dict(next=0, front=0)
    ready = [False] * N

    def take():
        i = st["front"]
        if i < N and ready[i]:                       # :316 a ready Finish at front takes precedence
            ready[i] = False
            st["front"] += 1
            return 1, i
        if st["next"] < N and st["next"] - i < WINDOW:   # :330 a Plan inside the window
            n = st["next"]
            st["next"] += 1
            return 0, n
        return None                                   # :335 wait

    jobs, heap, waiting = [], [], list(range(WORKERS))

    def dispatch(now, order):
        still = []
        for w in order:
            j = take()
            if j is None:
                still.append(w)
                continue
            kind, i = j
            d = seq[i]["P"] if kind == 0 else seq[i]["F"]
            heapq.heappush(heap, (now + d, w, kind, i))      # (time, worker) is unique: one job a worker
            jobs.append((w, kind, i, now, now + d))
        return still

    waiting = dispatch(0.0, waiting)
    while heap:
        t, w, kind, i = heapq.heappop(heap)
        done = [(w, kind, i)]
        while heap and heap[0][0] == t:
            _, w2, k2, i2 = heapq.heappop(heap)
            done.append((w2, k2, i2))
        for (_w, k, i_) in done:
            if k == 0:
                ready[i_] = True
        order = [d[0] for d in done] + waiting if completing_first else waiting + [d[0] for d in done]
        waiting = dispatch(t, order)
    assert st["front"] == N
    return jobs, seq


def chase_frac(g):
    """fraction of the Plan before the chase (the capture's binding point)"""
    return 1.0 - g["stage_us"][5] / g["P"] if g["open"] else 0.0


def bind(jobs, seq, late):
    """LIFO Buffer assignment by event time. Shipped: popped at take() (the Plan's t0). Late: popped at the
    Plan's chase start for Open (Program-route) blocks; runts bind at their own start (decline path).
    Frees (Finish end) sort before binds at the same instant. Returns buf of each block and binding times,
    the swap time of each Open Plan (capture; the same in both arms) and the Buffer count."""
    ev = []
    for k, (w, kind, i, t0, t1) in enumerate(jobs):
        if kind == 0:
            tb = t0 + chase_frac(seq[i]) * (t1 - t0) if late else t0
            ev.append((tb, 1, k))
        else:
            ev.append((t1, 0, k))
    ev.sort()
    free, nbuf, buf_of, bind_t = [], 0, {}, {}
    for t, typ, k in ev:
        i = jobs[k][2]
        if typ == 1:
            if free:
                b = free.pop()
            else:
                b = nbuf
                nbuf += 1
            buf_of[i] = b
            bind_t[i] = t
        else:
            free.append(buf_of[i])
    return buf_of, bind_t, nbuf


def check_ownership(jobs, seq, buf_of, bind_t):
    """one owner from pop to push: per Buffer, [bind, finish end] intervals are disjoint"""
    fin_end = {i: t1 for (w, kind, i, t0, t1) in jobs if kind == 1}
    per = {}
    for i, b in buf_of.items():
        per.setdefault(b, []).append((bind_t[i], fin_end[i], i))
    bad = 0
    for b, iv in per.items():
        iv.sort()
        for (a0, a1, _), (b0, b1, _) in zip(iv, iv[1:]):
            if b0 < a1:
                bad += 1
    return bad


# ----------------------------------------------------------------------------------------------- C: stream
def nl(x):
    return max(1, int(round(x / UNIT)))


SCR, TAPE, INP, OUTK, DICT = 1, 2, 3, 4, 5
KN = {SCR: "scratch", TAPE: "tape", INP: "input", OUTK: "output", DICT: "dict"}


def scratch_parts(g, kappa):
    """the inventor's footprint S (om_pool.footprint, code.md s7), split into its components; kappa scales
    every component. (name, lines, write stage, re-read stage or None)"""
    if not g["open"]:
        return [("syms", nl(kappa * (g["huff_syms"] + 2 * g["mtf_runs"] + 64)), 0, None)]
    edges = max(4 * g["m"], 16 * g["strips"] + 16 * g["init_nodes"])
    return [("syms", nl(kappa * g["huff_syms"]), 0, 1),            # written by Huffman, read by MTF
            ("runs", nl(kappa * 2 * g["mtf_runs"]), 1, 2),         # by MTF, read by Pass 1
            ("ranks", nl(kappa * 2 * g["m"]), 2, 4),               # by Pass 1, read by wiring
            ("wordtape", nl(kappa * g["put_bytes"]), 3, None),     # elimination's flat tape
            ("edges", nl(kappa * edges), 3, 5),                    # arena then links (wiring), read by the chase
            ("bands", nl(kappa * 8 * g["bands"]), 3, 4)]           # sealed, read by wiring


def dict_lines(g):
    return nl(17 * g["bands"] + 80 * g["bands_long"]) if g["open"] else 0


def tape_lines(g):
    return nl(512 * g["num_pages"]) if g["open"] else 1


STREAM_JOB = [None]   # job type of each access of the last stream_v2 (0 Plan, 1 Finish)


def stream_v2(jobs, seq, buf_of, kappa):
    """Own stream. One L3-visible access per line per (job, stage use). Addresses:
    scratch (1<<40 | w<<28 | part<<22 | j); tape (2<<40 | b<<24 | j); input/output new lines;
    dictionary sets (5<<40 | set<<24 | j), held by swap: Plan i writes D_i lines of its decoder's current set
    during the seal (last fifth of induction); at capture (chase start) the decoder's set and the Buffer's
    Program set are swapped (program.rs:86-88; the swap time is the same in both arms, only the Buffer
    differs); Finish i reads its Buffer's set in its first 30% (hot random slot reads; first touches)."""
    T, A, K, W, C, JT = [], [], [], [], [], []      # time, address, kind, write, core, job type
    nin = nout = 0
    nsets = 0
    dec_set = {}
    for w in range(WORKERS):
        dec_set[w] = nsets
        nsets += 1
    buf_set = {}
    # swaps happen in capture-time order; collect Open plan capture events first
    plans = [(t0 + chase_frac(seq[i]) * (t1 - t0), k) for k, (w, kind, i, t0, t1) in enumerate(jobs) if kind == 0]
    plans.sort()
    set_written = {}       # block -> set id written by its Plan (decoder set at seal; = the set later in Program)
    set_read = {}          # block -> set id its Finish reads (Buffer's set after its capture)
    # the set a Plan writes is the decoder's set at its seal time; the decoder's set changes only at its own
    # captures, so it is the set the decoder holds after its previous capture: process captures in order
    for tc, k in plans:
        w, kind, i, t0, t1 = jobs[k]
        g = seq[i]
        if not g["open"]:
            continue
        set_written[i] = dec_set[w]
        b = buf_of[i]
        if b not in buf_set:
            buf_set[b] = nsets
            nsets += 1
        dec_set[w], buf_set[b] = buf_set[b], dec_set[w]
        set_read[i] = buf_set[b]
        assert set_read[i] == set_written[i]
    for (w, kind, i, t0, t1) in jobs:
        g = seq[i]
        if kind == 0:
            P = t1 - t0
            st = np.array(g["stage_us"])
            if g["open"]:
                f = np.concatenate([[0.0], np.cumsum(st) / st.sum()])
            else:
                f = np.array([0, 1, 1, 1, 1, 1, 1.0])
            bounds = [(t0 + f[s] * P, t0 + f[s + 1] * P) for s in range(6)]
            ni = nl(0.4748 * g["huff_syms"]) if g["open"] else 1
            a0, a1 = bounds[0]
            T.append(np.linspace(a0, a1, ni, endpoint=False))
            A.append((INP << 40) + nin + np.arange(ni, dtype=np.int64))
            K.append(np.full(ni, INP, np.int8))
            W.append(np.zeros(ni, bool))
            C.append(np.full(ni, w, np.int8))
            JT.append(np.zeros(ni, np.int8))
            nin += ni
            for p, (name, nlines, ws, rs) in enumerate(scratch_parts(g, kappa)):
                base = (SCR << 40) + (w << 28) + (p << 22)
                for s, wr in ((ws, True), (rs, False)):
                    if s is None:
                        continue
                    a0, a1 = bounds[s]
                    T.append(np.linspace(a0, a1, nlines, endpoint=False))
                    A.append(base + np.arange(nlines, dtype=np.int64))
                    K.append(np.full(nlines, SCR, np.int8))
                    W.append(np.full(nlines, wr, bool))
                    C.append(np.full(nlines, w, np.int8))
                    JT.append(np.zeros(nlines, np.int8))
            if g["open"]:
                nd = dict_lines(g)
                a0, a1 = bounds[3]
                s0 = a0 + 0.8 * (a1 - a0)
                T.append(np.linspace(s0, a1, nd, endpoint=False))
                A.append((DICT << 40) + (set_written[i] << 24) + np.arange(nd, dtype=np.int64))
                K.append(np.full(nd, DICT, np.int8))
                W.append(np.ones(nd, bool))
                C.append(np.full(nd, w, np.int8))
                JT.append(np.zeros(nd, np.int8))
            nt = tape_lines(g)
            a0, a1 = bounds[5] if g["open"] else (t0 + 0.99 * P, t1)
            T.append(np.linspace(a0, a1, nt, endpoint=False))
            A.append((TAPE << 40) + (buf_of[i] << 24) + np.arange(nt, dtype=np.int64))
            K.append(np.full(nt, TAPE, np.int8))
            W.append(np.ones(nt, bool))
            C.append(np.full(nt, w, np.int8))
            JT.append(np.zeros(nt, np.int8))
        else:
            F = t1 - t0
            nt, no = tape_lines(g), nl(g["out_bytes"])
            T.append(np.linspace(t0, t1, nt, endpoint=False))
            A.append((TAPE << 40) + (buf_of[i] << 24) + np.arange(nt, dtype=np.int64))
            K.append(np.full(nt, TAPE, np.int8))
            W.append(np.zeros(nt, bool))
            C.append(np.full(nt, w, np.int8))
            JT.append(np.ones(nt, np.int8))
            T.append(np.linspace(t0, t1, no, endpoint=False) + 1e-7)
            A.append((OUTK << 40) + nout + np.arange(no, dtype=np.int64))
            K.append(np.full(no, OUTK, np.int8))
            W.append(np.ones(no, bool))
            C.append(np.full(no, w, np.int8))
            JT.append(np.ones(no, np.int8))
            nout += no
            if g["open"]:
                nd = dict_lines(g)
                T.append(np.linspace(t0, t0 + 0.3 * F, nd, endpoint=False) + 2e-7)
                A.append((DICT << 40) + (set_read[i] << 24) + np.arange(nd, dtype=np.int64))
                K.append(np.full(nd, DICT, np.int8))
                W.append(np.zeros(nd, bool))
                C.append(np.full(nd, w, np.int8))
                JT.append(np.ones(nd, np.int8))
    t = np.concatenate(T)
    o = np.argsort(t, kind="stable")
    a = np.concatenate(A)[o]
    k = np.concatenate(K)[o]
    wr = np.concatenate(W)[o]
    c = np.concatenate(C)[o]
    STREAM_JOB[0] = np.concatenate(JT)[o]
    return a, k, wr, c


def stream_v1(jobs, seq, buf_of, kappa):
    """the inventor's stream semantics (om_cache.stream) re-expressed on this replay: scratch + input over the
    first 80% of a Plan, all B bytes (tape + dictionary, om_pool.footprint) written to the Buffer over the
    last 20%, read back interleaved with the output over the Finish"""
    import om_pool as P
    import om_cache as Cm
    rows = [(w, kind, i, t0, t1, buf_of[i]) for (w, kind, i, t0, t1) in jobs]
    J = np.array(rows, dtype=[("w", "i4"), ("kind", "i1"), ("blk", "i4"), ("t0", "f8"), ("t1", "f8"), ("buf", "i4")])
    pseq = [dict(g) for g in seq]
    a, k, w, z = Cm.stream(J, pseq, kappa)
    # inventor kinds: 1 scratch 2 tape 3 input 4 output (same codes); core not needed
    return a, k, w, np.zeros(a.size, np.int8)


def fa_lru(a, k, wr, core=None, l2=False, job=None):
    """fully associative LRU of L3_LINES; zero fill for output lines and the call's first touch of any other
    line. Returns fills / write-backs by kind and, with l2, per-core LRU L2s (inclusive: an L3 eviction
    back-invalidates) and the count of writes that find the line in another core's L2, by kind."""
    al, kl, wl = a.tolist(), k.tolist(), wr.tolist()
    cl = core.tolist() if core is not None else None
    jl = job.tolist() if job is not None else [0] * len(al)
    FJ.clear()
    FJ.extend([[0, 0] for _ in range(6)])
    d = OrderedDict()
    seen = set()
    fill = [0] * 6
    wb = [0] * 6
    snoop = [0] * 6
    snoop_any = [0] * 6
    L2 = [OrderedDict() for _ in range(WORKERS)] if l2 else None
    holders = {} if l2 else None
    move = d.move_to_end
    pop = d.popitem
    for x in range(len(al)):
        ad = al[x]
        kd = kl[x]
        w = wl[x]
        if ad in d:
            move(ad)
            if w:
                d[ad] = True
        else:
            if len(d) >= L3_LINES:
                old, dirty = pop(last=False)
                if dirty:
                    wb[old >> 40] += 1
                if l2:                                  # inclusive L3: back-invalidate every L2 copy
                    holders.pop(old, None)
                    for q2 in L2:
                        q2.pop(old, None)
            d[ad] = w
            if kd != OUTK and ad not in seen:
                seen.add(ad)
            elif kd != OUTK:
                fill[kd] += 1
                FJ[kd][jl[x]] += 1
        if l2:
            cc = cl[x]
            if kd in (TAPE, DICT):
                h = holders.get(ad)
                if w and h:
                    others = [o for o in h if o != cc]
                    if others:
                        snoop[kd] += 1
                        snoop_any[kd] += len(others)
                        for o in others:
                            L2[o].pop(ad, None)
                            h.discard(o)
                if h is None:
                    holders[ad] = h = set()
                h.add(cc)
            q = L2[cc]
            if ad in q:
                q.move_to_end(ad)
            else:
                q[ad] = True
                if len(q) > L2_LINES:
                    ev, _ = q.popitem(last=False)
                    hh = holders.get(ev)
                    if hh is not None:
                        hh.discard(cc)
                        if not hh:
                            del holders[ev]
    return fill, wb, snoop, snoop_any


FJ = []   # fills by kind and job type (Plan, Finish) of the last fa_lru


def per_block(v, nopen):
    return round(v * UNIT / 1e3 / nopen, 1)


def summarise(fill, wb, nopen):
    by = {KN[x]: [per_block(fill[x], nopen), per_block(wb[x], nopen)] for x in KN if fill[x] or wb[x]}
    R = sum(fill[x] for x in (SCR, TAPE, DICT))
    Wt = sum(wb[x] for x in (SCR, TAPE, DICT))
    return dict(induced_R=per_block(R, nopen), induced_W=per_block(Wt, nopen), by_kind=by)


def interp(pts, x):
    pts = sorted(pts)
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        if x0 <= x <= x1:
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    (x0, y0), (x1, y1) = (pts[0], pts[1]) if x < pts[0][0] else (pts[-2], pts[-1])
    return y0 + (y1 - y0) * (x - x0) / (x1 - x0)


def inverse(pts, y):
    return interp([(b, a) for a, b in pts], y)


def calibrate(run_fn, kappas):
    """run_fn(kappa, arm) -> summary; kappa_cal where the shipped arm reads MEAS_R; both arms at kappa_cal"""
    rs = {arm: {kp: run_fn(kp, arm) for kp in kappas} for arm in ("shipped", "late")}
    kc = inverse([(kp, r["induced_R"]) for kp, r in rs["shipped"].items()], MEAS_R)
    res = {}
    for arm in rs:
        R = interp([(kp, r["induced_R"]) for kp, r in rs[arm].items()], kc)
        W = interp([(kp, r["induced_W"]) for kp, r in rs[arm].items()], kc)
        res[arm] = (R, W)
    rem = 1 - sum(res["late"]) / sum(res["shipped"])
    remR = 1 - res["late"][0] / res["shipped"][0]
    return dict(kappa_cal=round(kc, 4), shipped=[round(x, 1) for x in res["shipped"]],
                late=[round(x, 1) for x in res["late"]], removed=round(rem, 4), removed_R=round(remR, 4),
                points={arm: {str(kp): r for kp, r in v.items()} for arm, v in rs.items()})


# ----------------------------------------------------------------------------------------------- F: exactness
PATHS = ["PROG_OK", "PROG_REF_FIN_pre", "PROG_REF_FIN_post", "PROG_REF_INV_pre", "PROG_REF_INV_post",
         "SMALL_FIN", "SMALL_INV", "MTF"]
# PROG_*: Open, reads_runs, n >= 65,536 (contiguous.rs:144-150). _pre: try_program refuses before the capture
# (cap, within_cap or construct_capped, open.rs:3591-3611), _post: capture refuses (program.rs:63-84) after the
# late binding. FIN = RunsInvertResult::FinishedCrc (settled), INV = Inverted (or NotHandled: same state).
PLACEMENTS = ["shipped", "late_full", "late_prog_at_capture_only", "late_no_settled", "late_literal"]


def plan_effect(state, path, placement):
    """apply one Plan to a recycled Buffer's state (program_len or None, settled, runs_nonempty) and return
    (state, intended finish path)"""
    prog, settled, runs = state

    def reset(prog_too, settled_too):
        nonlocal prog, settled
        if prog_too and prog is not None:
            prog = 0
        if settled_too:
            settled = None

    if placement == "shipped":                       # contiguous.rs:139-143, at plan start, every path
        reset(True, True)
    prog_route = path.startswith("PROG")
    if prog_route:
        if prog is None:                              # :151 get_or_insert_with before try_program (shipped)
            prog = 0 if placement == "shipped" else prog
    capture_bind = path in ("PROG_OK",) or path.endswith("_post")
    # late placements: the binding site of this plan
    if placement != "shipped":
        at_capture = capture_bind
        if placement == "late_full":
            reset(True, True)
        elif placement == "late_prog_at_capture_only":
            reset(at_capture, True)
        elif placement == "late_no_settled":
            reset(True, False)
        elif placement == "late_literal":
            reset(at_capture, False)
        if prog_route and capture_bind and prog is None:
            prog = 0                                  # get_or_insert at the capture binding
    if path == "PROG_OK":
        prog = 7                                      # capture success: self.len = end (program.rs:89)
        return (prog, settled, runs), "program"
    if path.endswith("FIN") or "FIN_" in path:
        settled = "crc"                               # :174 settled_crc = Some(crc); runs cleared :175
        runs = False
        return (prog, settled, runs), "settled"
    # INV / NotHandled / MTF: rle::plan -> find_runs clears and refills runs (rle.rs:494)
    runs = True
    return (prog, settled, runs), "runs"


def finish_dispatch(state):
    prog, settled, runs = state                      # Buffer::finish, contiguous.rs:219-242
    if settled is not None:
        return "settled"
    if prog is not None and prog != 0:
        return "program"
    return "runs" if runs else "literal"


def exactness():
    res = {}
    for pl in PLACEMENTS:
        bad, first, total = 0, None, 0
        for L in range(1, 5):
            for seqp in itertools.product(PATHS, repeat=L):
                state = (None, None, False)          # a new Buffer: program None, settled None, runs empty
                for path in seqp:
                    state, want = plan_effect(state, path, pl)
                    got = finish_dispatch(state)
                    total += 1
                    ok = got == want or (want == "runs" and got == "literal")
                    if not ok:
                        bad += 1
                        if first is None or len(seqp) < len(first[0]):
                            first = (seqp, path, want, got)
        res[pl] = dict(finishes_checked=total, wrong_dispatch=bad,
                       shortest_counterexample=None if first is None else
                       dict(sequence=list(first[0]), at=first[1], intended=first[2], dispatched=first[3]))
    return res


# ----------------------------------------------------------------------------------------------- main
def main():
    secs = [a for a in sys.argv[1:] if len(a) == 1] or list("ABCDEF")
    res = json.load(open(JSON_OUT)) if os.path.exists(JSON_OUT) else {}
    t00 = time.time()

    if "A" in secs:
        import om_pool as P
        import om_cache as Cm
        B, _ = P.blocks()
        seq = [g for _ in range(P.COPIES) for g in B]
        J, mk, busy, nbuf = P.simulate(B, "shipped")
        s = P.stats(J, mk, busy, nbuf, seq)
        J2, nb2 = P.late_bind(J)
        A = dict(buffers_shipped=nbuf, buffers_late=nb2, makespan_ms=s["makespan_ms"],
                 own_finish_open=s["own_finish_open"], pending_mean=s["pending_mean"], cache={})
        say(f"[A] inventor pool: Buffers {nbuf} -> {nb2} late; makespan {s['makespan_ms']} ms; own finishes "
            f"{s['own_finish_open']}/932; pending mean {s['pending_mean']}")
        runs = [("QLRU", 1.2), ("QLRU", 1.25), ("QLRU-A", 1.25)]
        k3 = round(1.216 * (1101.1 - 140.1) / 1101.1, 4)
        runs += [("QLRU", k3)]
        for pol, kp in runs:
            for arm, JJ in (("shipped", J), ("shipped-late", J2)):
                r = Cm.run(pol, JJ, seq, kp)
                A["cache"][f"{arm} {pol} {kp}"] = [r["induced_read_KB_block"], r["induced_write_KB_block"],
                                                    r["by_kind_KB_block"]]
                say(f"[A] {arm:12s} {pol:6s} k {kp:.4f}: R {r['induced_read_KB_block']} W "
                    f"{r['induced_write_KB_block']} {r['by_kind_KB_block']}")
        sh = A["cache"][f"shipped QLRU {k3}"]
        la = A["cache"][f"shipped-late QLRU {k3}"]
        A["p3940_QLRU"] = dict(kappa=k3, removed=round(1 - (la[0] + la[1]) / (sh[0] + sh[1]), 4))
        say(f"[A] #3940 QLRU kappa {k3}: LateBuffer removes {A['p3940_QLRU']['removed']}")
        # om_price's interpolation, recomputed from the committed arms files
        comm = {}
        for pol in ("LRU", "QLRU", "QLRU-A", "SRRIP"):
            d = json.load(open(os.path.join(OUT, f"om_cache-arms-{pol}.json")))["results"]
            pts = {}
            for r in d:
                pts.setdefault(r["arm"], {})[r["kappa"]] = (r["induced_read_KB_block"], r["induced_write_KB_block"])
            sp = pts["shipped"]
            kc = inverse([(kk, v[0]) for kk, v in sp.items()], MEAS_R)
            sW = interp([(kk, v[1]) for kk, v in sp.items()], kc)
            lp = pts["shipped-late"]
            lR = interp([(kk, v[0]) for kk, v in lp.items()], kc)
            lW = interp([(kk, v[1]) for kk, v in lp.items()], kc)
            comm[pol] = dict(kappa_cal=round(kc, 4), removed=round(1 - (lR + lW) / (MEAS_R + sW), 4),
                             removed_R=round(1 - lR / MEAS_R, 4), footprint_ok=kc * 1101.1 <= 1400)
        best_ok = max(v["removed"] for v in comm.values() if v["footprint_ok"])
        A["committed_interp"] = comm
        A["inventor_ceiling_fc"] = round(POOL * best_ok - 0.014, 2)
        A["inventor_ceiling_srrip"] = round(POOL * comm["SRRIP"]["removed"] - 0.014, 2)
        A["inventor_realistic"] = round(POOL * 17.5 / 25.96 * comm["QLRU-A"]["removed"] - 0.035, 2)
        A["inventor_low"] = round(POOL * 0.5 * min(v["removed"] for v in comm.values()) - 0.093, 2)
        say(f"[A] committed interpolation: {comm}")
        say(f"[A] inventor prices reproduced: ceiling (fc) {A['inventor_ceiling_fc']}, SRRIP "
            f"{A['inventor_ceiling_srrip']}, realistic {A['inventor_realistic']}, low {A['inventor_low']}")
        res["A"] = A
        save(res, "A")

    if "B" in secs or "C" in secs or "D" in secs or "Q" in secs:
        blocks = load_blocks()
        jobs, seq = replay(blocks)
        nopen = sum(1 for g in seq if g["open"])
        bs, ts, nbs = bind(jobs, seq, late=False)
        bl, tl, nbl = bind(jobs, seq, late=True)

    if "B" in secs:
        import om_pool as P
        PB, _ = P.blocks()
        J, mk, busy, nbuf = P.simulate(PB, "shipped")
        mine = sorted((w, kind, i, round(t0, 6), round(t1, 6)) for (w, kind, i, t0, t1) in jobs)
        theirs = sorted((int(j["w"]), int(j["kind"]), int(j["blk"]), round(float(j["t0"]), 6),
                         round(float(j["t1"]), 6)) for j in J)
        same = mine == theirs
        mk_mine = max(j[4] for j in jobs) / 1e3
        own = {i: w for (w, kind, i, t0, t1) in jobs if kind == 0}
        own_fin = sum(1 for (w, kind, i, t0, t1) in jobs if kind == 1 and seq[i]["open"] and own[i] == w)
        jobs_w, _ = replay(blocks, completing_first=False)
        _, _, nbs_w = bind(jobs_w, seq, False)
        _, _, nbl_w = bind(jobs_w, seq, True)
        fr = [chase_frac(g) for g in blocks if g["open"]]
        blocks_c = load_blocks(chase_ms=29.2)
        jobs_c, seq_c = replay(blocks_c)
        _, _, nbs_c = bind(jobs_c, seq_c, False)
        _, _, nbl_c = bind(jobs_c, seq_c, True)
        frc = [chase_frac(g) for g in blocks_c if g["open"]]
        # dead interval of a recycled Buffer: last Finish end of its previous block -> its first tape write
        def dead(buf_of, late, jb, sq):
            fin_end = {i: t1 for (w, kind, i, t0, t1) in jb if kind == 1}
            first_write = {i: t0 + chase_frac(sq[i]) * (t1 - t0) for (w, kind, i, t0, t1) in jb if kind == 0}
            per = {}
            for i, b in buf_of.items():
                per.setdefault(b, []).append(i)
            gaps = []
            for b, blks in per.items():
                blks.sort(key=lambda i: first_write[i])
                for p, q in zip(blks, blks[1:]):
                    if sq[q]["open"]:
                        gaps.append(first_write[q] - fin_end[p])
            return np.array(gaps)
        gs, gl = dead(bs, False, jobs, seq), dead(bl, True, jobs, seq)
        Pm = np.mean([g["P"] for g in blocks if g["open"]])
        Bres = dict(schedule_identical_to_inventor=same, makespan_ms=round(mk_mine, 3), own_finish_open=own_fin,
                    buffers=dict(shipped=nbs, late=nbl), buffers_waiters_first=dict(shipped=nbs_w, late=nbl_w),
                    buffers_corrected_chase=dict(shipped=nbs_c, late=nbl_c),
                    chase_start_frac=dict(mean=round(float(np.mean(fr)), 4), p10=round(float(np.percentile(fr, 10)), 4),
                                          p90=round(float(np.percentile(fr, 90)), 4),
                                          corrected_mean=round(float(np.mean(frc)), 4)),
                    ownership_violations=dict(shipped=check_ownership(jobs, seq, bs, ts),
                                              late=check_ownership(jobs, seq, bl, tl)),
                    dead_interval_us=dict(shipped_mean=round(float(gs.mean()), 1),
                                          shipped_p50=round(float(np.median(gs)), 1),
                                          late_mean=round(float(gl.mean()), 1), late_p50=round(float(np.median(gl)), 1),
                                          shrink_over_P=round(float((gs.mean() - gl.mean()) / Pm), 3)))
        say(f"[B] own replay identical to the inventor's schedule: {same}; makespan {mk_mine:.3f} ms; own "
            f"finishes {own_fin}/932")
        say(f"[B] Buffers shipped {nbs} -> late {nbl} (waiters-first ties {nbs_w} -> {nbl_w}; corrected chase "
            f"{nbs_c} -> {nbl_c}); chase start at {Bres['chase_start_frac']}")
        say(f"[B] ownership violations {Bres['ownership_violations']}; dead interval of a recycled Buffer "
            f"{Bres['dead_interval_us']}")
        res["B"] = Bres
        save(res, "B")

    if "C" in secs:
        Cres = {}
        def run_v2(kp, arm):
            buf = bs if arm == "shipped" else bl
            a, k, wr, c = stream_v2(jobs, seq, buf, kp)
            f, wb, _, _ = fa_lru(a, k, wr)
            return summarise(f, wb, nopen)
        def run_v1(kp, arm):
            buf = bs if arm == "shipped" else bl
            a, k, wr, c = stream_v1(jobs, seq, buf, kp)
            f, wb, _, _ = fa_lru(a, k, wr)
            return summarise(f, wb, nopen)
        t = time.time()
        Cres["v1_inventor_stream_FA_LRU"] = calibrate(run_v1, [1.0, 1.1, 1.2])
        say(f"[C] inventor stream, FA-LRU: {dict((k, v) for k, v in Cres['v1_inventor_stream_FA_LRU'].items() if k != 'points')} ({time.time() - t:.0f} s)")
        t = time.time()
        Cres["v2_own_stream_FA_LRU"] = calibrate(run_v2, [1.1, 1.2, 1.3, 1.4])
        say(f"[C] own stream (dictionary by swap), FA-LRU: {dict((k, v) for k, v in Cres['v2_own_stream_FA_LRU'].items() if k != 'points')} ({time.time() - t:.0f} s)")
        # the same stream in the inventor's QLRU-A cache (l3evict_sim.Cache, unchanged)
        import l3evict_sim as E
        def run_q(kp, arm):
            buf = bs if arm == "shipped" else bl
            a, k, wr, c = stream_v2(jobs, seq, buf, kp)
            first = np.zeros(a.size, bool)
            _, fi = np.unique(a, return_index=True)
            first[fi] = True
            z = (k == OUTK) | first
            cache = E.Cache("QLRU-A", 1)
            E.Cache.kinds = KN
            acc = cache.access
            for ad, kd, w, zz in zip(a.tolist(), k.tolist(), wr.tolist(), z.tolist()):
                acc(ad, KN[kd], w, zz)
            by = {x: [round(v[0] * UNIT / 1e3 / nopen, 1), round(v[1] * UNIT / 1e3 / nopen, 1)] for x, v in cache.by.items()}
            R = sum(by.get(x, [0, 0])[0] for x in ("scratch", "tape", "dict"))
            Wt = sum(by.get(x, [0, 0])[1] for x in ("scratch", "tape", "dict"))
            return dict(induced_R=round(R, 1), induced_W=round(Wt, 1), by_kind=by)
        t = time.time()
        Cres["v2_own_stream_QLRU-A"] = calibrate(run_q, [1.15, 1.2])
        say(f"[C] own stream, inventor's QLRU-A class: {dict((k, v) for k, v in Cres['v2_own_stream_QLRU-A'].items() if k != 'points')} ({time.time() - t:.0f} s)")
        # #3940: the run records leave the scratch (kappa x (S - runs)/S): own stream, FA-LRU
        def run_v2_3940(kp, arm):
            buf = bs if arm == "shipped" else bl
            a, k, wr, c = stream_v2(jobs, seq, buf, kp)
            keep = ~(((a >> 40) == SCR) & (((a >> 22) & 0x3F) == 1))     # drop part 1 (run records)
            f, wb, _, _ = fa_lru(a[keep], k[keep], wr[keep])
            return summarise(f, wb, nopen)
        kc2 = Cres["v2_own_stream_FA_LRU"]["kappa_cal"]
        r3s, r3l = run_v2_3940(kc2, "shipped"), run_v2_3940(kc2, "late")
        Cres["v2_p3940_FA_LRU"] = dict(kappa=kc2, shipped=[r3s["induced_R"], r3s["induced_W"]],
                                       late=[r3l["induced_R"], r3l["induced_W"]],
                                       removed=round(1 - (r3l["induced_R"] + r3l["induced_W"]) /
                                                     (r3s["induced_R"] + r3s["induced_W"]), 4),
                                       pool_scale=round((r3s["induced_R"] + r3s["induced_W"]) /
                                                        sum(Cres["v2_own_stream_FA_LRU"]["shipped"]), 4))
        say(f"[C] #3940 (no run records), own stream FA-LRU at kappa {kc2}: {Cres['v2_p3940_FA_LRU']}")
        res["C"] = Cres
        save(res, "C")

    if "Q" in secs and "C" not in secs:
        import l3evict_sim as E
        def run_q(kp, arm):
            buf = bs if arm == "shipped" else bl
            a, k, wr, c = stream_v2(jobs, seq, buf, kp)
            first = np.zeros(a.size, bool)
            _, fi = np.unique(a, return_index=True)
            first[fi] = True
            z = (k == OUTK) | first
            cache = E.Cache("QLRU-A", 1)
            E.Cache.kinds = KN
            acc = cache.access
            for ad, kd, w, zz in zip(a.tolist(), k.tolist(), wr.tolist(), z.tolist()):
                acc(ad, KN[kd], w, zz)
            by = {x: [round(v[0] * UNIT / 1e3 / nopen, 1), round(v[1] * UNIT / 1e3 / nopen, 1)] for x, v in cache.by.items()}
            R = sum(by.get(x, [0, 0])[0] for x in ("scratch", "tape", "dict"))
            Wt = sum(by.get(x, [0, 0])[1] for x in ("scratch", "tape", "dict"))
            return dict(induced_R=round(R, 1), induced_W=round(Wt, 1), by_kind=by)
        t = time.time()
        q = calibrate(run_q, [1.15, 1.2])
        say(f"[Q] own stream, inventor's QLRU-A class (bracketing points): "
            f"{dict((k, v) for k, v in q.items() if k != 'points')} ({time.time() - t:.0f} s)")
        cur = json.load(open(JSON_OUT))
        res["C"] = cur["C"]
        res["C"]["v2_own_stream_QLRU-A_first_probe_extrapolated"] = res["C"].pop("v2_own_stream_QLRU-A", None)
        res["C"]["v2_own_stream_QLRU-A"] = q
        save(res, "C")

    if "D" in secs:
        kc2 = res["C"]["v2_own_stream_FA_LRU"]["kappa_cal"]
        Dres = {}
        for arm, buf in (("shipped", bs), ("late", bl)):
            t = time.time()
            a, k, wr, c = stream_v2(jobs, seq, buf, kc2)
            f, wb, sn, sna = fa_lru(a, k, wr, core=c, l2=True, job=STREAM_JOB[0])
            s = summarise(f, wb, nopen)
            fj = {KN[x]: dict(plan=per_block(FJ[x][0], nopen), finish=per_block(FJ[x][1], nopen))
                  for x in (SCR, TAPE, DICT)}
            Dres[arm] = dict(summary=s, fills_KB_block_by_job=fj,
                             writes_finding_line_in_other_L2={KN[x]: sn[x] for x in (TAPE, DICT)},
                             real_lines_x1={KN[x]: round(sn[x] * 8 / COPIES) for x in (TAPE, DICT)})
            say(f"[D] {arm}: fills KB/block by job {fj}")
            say(f"[D] {arm}: writes that find the line in another core's L2 (scaled lines x4) "
                f"tape {sn[TAPE]} dict {sn[DICT]}; real lines x1 {Dres[arm]['real_lines_x1']} ({time.time() - t:.0f} s)")
        extra = Dres["late"]["real_lines_x1"]["tape"] - Dres["shipped"]["real_lines_x1"]["tape"]
        Dres["extra_snooped_real_lines_x1"] = extra
        Dres["price_ns_per_line"] = [0, 1, 4]
        Dres["cost_ms_x1"] = [round(extra * p * 1e-6, 3) for p in (0, 1, 4)]
        say(f"[D] extra cross-core RFO snoops x1 {extra} real lines -> {Dres['cost_ms_x1']} ms x1 at 0/1/4 ns")
        res["D"] = Dres
        save(res, "D")

    if "E" in secs:
        A, C, D = res.get("A", {}), res.get("C", {}), res.get("D", {})
        inv = A.get("committed_interp", {})
        own = C.get("v2_own_stream_FA_LRU", {}).get("removed")
        ownq = C.get("v2_own_stream_QLRU-A", {}).get("removed")
        v1 = C.get("v1_inventor_stream_FA_LRU", {}).get("removed")
        inv_best = max(v["removed"] for v in inv.values() if v["footprint_ok"]) if inv else None
        lock = [431 * 60e-6, 431 * 150e-6, 431 * 400e-6]        # every Plan binds once (233 Open + 198 runts x1)
        snoopc = D.get("cost_ms_x1", [0, 0, 0])
        costs = [round(lock[i] + snoopc[i], 3) for i in range(3)]
        rows = {}
        models = [("inventor model, best footprint-consistent (QLRU-A)", inv_best, 1.0),
                  ("inventor model, SRRIP (footprint outside the hot set)", inv.get("SRRIP", {}).get("removed"), 1.0),
                  ("inventor stream in own FA-LRU", v1, 1.0),
                  ("own stream (dictionary by swap), FA-LRU", own, 1.0),
                  ("own stream, inventor QLRU-A class", ownq, 1.0)]
        p39 = A.get("p3940_QLRU", {})
        if p39:
            models.append(("#3940 head, inventor model QLRU (pool x 0.824)", p39["removed"], 2119.6 / 2572.8))
        c39 = C.get("v2_p3940_FA_LRU")
        if c39:
            models.append(("#3940 head, own stream FA-LRU (pool x %.3f)" % c39["pool_scale"], c39["removed"],
                           c39["pool_scale"]))
        models.append(("held-out shape, inventor model QLRU (pool x 2.157, model-scaled, UNKNOWN)", 0.0461,
                       5549.9 / 2572.8))
        for name, rem, scale in models:
            if rem is None:
                continue
            bb = rem * INDUCED_BB * scale
            rows[name] = dict(removed=rem, pool_scale=round(scale, 4), removed_B_per_B=round(bb, 3),
                              inventor_price_pool_all=round(POOL * scale * rem - costs[0], 2),
                              ceiling_pool_cpi=round(POOL_CPI * scale * rem - costs[0], 2),
                              central_cpi_nowire=round(POOL_CPI_NOWIRE * scale * rem - costs[1], 2),
                              capacity_price_low_geo_high=[round(bb * CAP_PRICE[0] - costs[2], 2),
                                                           round(bb * CAP_PRICE[1] - costs[1], 2),
                                                           round(bb * CAP_PRICE[2] - costs[0], 2)])
        x1 = [r for n, r in rows.items() if not n.startswith(("#3940", "held-out"))]
        fc = [rows["inventor model, best footprint-consistent (QLRU-A)"]] + \
            [r for n, r in rows.items() if n.startswith(("inventor stream", "own stream"))]
        ownrows = [r for n, r in rows.items() if n.startswith("own stream")]
        ceiling = max(max(r["capacity_price_low_geo_high"][2], r["ceiling_pool_cpi"]) for r in fc)
        realistic = float(np.mean([r["capacity_price_low_geo_high"][1] for r in ownrows]))
        realistic_cpi = float(np.mean([r["central_cpi_nowire"] for r in ownrows]))
        low = min(r["capacity_price_low_geo_high"][0] for r in ownrows)
        res["E"] = dict(costs_ms_x1_floor_real_high=costs, lock_ms_x1=[round(x, 3) for x in lock],
                        snoop_ms_x1=snoopc, rows=rows,
                        checker_ceiling_ms_x1=round(ceiling, 2), checker_realistic_ms_x1=round(realistic, 2),
                        checker_realistic_cpi_route_ms_x1=round(realistic_cpi, 2), checker_low_ms_x1=round(low, 2),
                        bar=BAR, clears_bar=ceiling >= BAR)
        for k_, v in rows.items():
            say(f"[E] {k_}: {v}")
        say(f"[E] checker: ceiling {ceiling:.2f}, realistic {realistic:.2f} (CPI route {realistic_cpi:.2f}), "
            f"low {low:.2f} ms x1; costs floor/real/high {costs}; bar {BAR}")
        save(res, "E")

    if "F" in secs:
        Fres = exactness()
        for k_, v in Fres.items():
            say(f"[F] {k_}: {v}")
        res["F"] = Fres
        save(res, "F")

    say(f"total {time.time() - t00:.0f} s")
    with open(TXT_OUT, "a") as f:
        f.write("\n".join(LOG) + "\n")


if __name__ == "__main__":
    main()
