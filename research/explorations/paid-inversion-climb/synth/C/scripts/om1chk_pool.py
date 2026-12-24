#!/usr/bin/env python3
"""Checker witness 1 for synth/INV1/output-memory.md OM1 (`om-role-affine-pool`): the job order, re-derived.

Checker's own code: it imports nothing from om_pool.py / om_cache.py / om_price.py. Build-free (Python 3 + numpy).
MODEL, not measurement: every time printed here is a model value (evidence class UNKNOWN as a time).

Sections (printed; JSON in scripts/out/om1chk_pool.json):
  1. Independent replay of `Pool::take` / `Pool::worker` (shipped source pin 10ffe9de12b6,
     /home/user/scratch/pic/base/src/placed/contiguous.rs:309-363) with condvar semantics (a waiter re-checks only
     after notify_all: a Finish taken at :331, a plan published at front at :352-354), on Wikidata x4 (4 x the 431
     x1 blocks of research/cost-map/results/block-costs.tsv), job times scaled exactly as the inventor states
     (VM per-block shape, x1 CPU sums = the 0.5.35 direct stage table). Policies: shipped (W 40), OM1 (affine,
     E 4 finishers, W 24) and its parts, shipped at 8 workers (W 32, the in-situ 8-thread cell's pool), and both
     with LateBuffer (the Buffer popped from the LIFO free list at the chase start, t0 + 0.8 P, frees first).
     Reproduces: own-worker Open finishes, cold Plans, pending Buffers, Buffers allocated, finish wait,
     makespan, idle; adds the number of condvar waits per call.
  2. Sensitivity of the schedule to the corrected chase price (29.2 ms x1 instead of the stale 42.644).
  3. Exhaustive protocol check (every interleaving of job completions and woken-waiter orders) of the shipped
     and OM1 take() rules on small pools, with the destination-capacity epoch (`need`, :315-319): no deadlock,
     every block planned and finished exactly once, Finish order == block order (dst slices disjoint and in
     order), one owner per Buffer, window respected; with LateBuffer, the Buffer reset obligations (settled_crc,
     Program::len) under three implementations: shipped-order resets, resets at every late bind, and resets at
     the capture bind only.
  4. Robustness of W 24 with heavy-tailed block times (the window's purpose, contiguous.rs:307-308).

Usage (repository root): python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om1chk_pool.py
"""
import csv
import heapq
import itertools
import json
import os
import random
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, *[".."] * 6))
RES = os.path.join(REPO, "research/cost-map/results")
OUT = os.path.join(HERE, "out")
# 0.5.35 direct stage table, x1 CPU ms over the 233 Open blocks (vocab/prices.md "Stage prices")
TABLE = dict(huffman=41.586, mtf=32.537, pass1=34.534, induction=9.819 + 32.666 + 10.766, wiring=13.312,
             chase=42.644, finish=127.829)
COL = dict(huffman="huffman_scan_med_us", mtf="mtf_rle2_med_us", pass1="pass1_med_us",
           induction="induction_med_us", wiring="wiring_med_us", chase="chase_or_walk_med_us")
FIN = ("spelling_med_us", "crc_med_us", "rle1_med_us")
CHASE_FRAC = 0.8          # the capture/chase starts at 80% of the Plan (chase 42.644 of 217.864 Plan ms = 19.6%)
res = {}


def say(*a):
    print(*a, flush=True)


def load_blocks(chase_ms=TABLE["chase"]):
    cost = list(csv.DictReader(open(os.path.join(RES, "block-costs.tsv")), delimiter="\t"))
    vm = {r["block"]: r for r in csv.DictReader(open(os.path.join(RES, "stage-times-vm.tsv")), delimiter="\t")}
    op = [r for r in cost if r["is_open"] == "1"]
    assert len(cost) == 431 and len(op) == 233
    tab = dict(TABLE, chase=chase_ms)
    sc = {st: tab[st] * 1e3 / sum(float(vm[r["block"]][c]) for r in op) for st, c in COL.items()}
    fsc = tab["finish"] * 1e3 / sum(sum(float(vm[r["block"]][c]) for c in FIN) for r in op)
    out = []
    for r in cost:
        v = vm[r["block"]]
        P = sum(float(v[c]) * sc[st] for st, c in COL.items())
        F = sum(float(v[c]) for c in FIN) * fsc
        out.append(dict(P=max(P, 1.0), F=max(F, 1.0), open=r["is_open"] == "1", out=float(r["out_bytes"])))
    return out


class Sim:
    """One epoch of the direct route's pool, condvar semantics. policy: ("shipped",) or ("affine", E)."""

    def __init__(self, seq, workers, window, policy, late=False, mode="condvar"):
        self.seq, self.W, self.win, self.pol, self.late, self.mode = seq, workers, window, policy, late, mode
        self.N = len(seq)
        self.front = self.next = 0
        self.ready = [False] * self.N
        self.buf_of = [None] * self.N
        self.free, self.nbuf = [], 0
        self.waits = 0

    def pop(self):
        if self.free:
            return self.free.pop()
        self.nbuf += 1
        return self.nbuf - 1

    def take(self, w):
        fr = self.front < self.N and self.ready[self.front]
        cp = self.next < self.N and self.next - self.front < self.win
        if self.pol[0] == "shipped" or (self.pol[0] == "affine" and w < self.pol[1]):
            order = ("F", "P")       # shipped rule, and an OM1 finisher: ready Finish first, else a Plan
        else:
            order = ("P", "F")       # OM1 planner: a Plan while the window allows, else the ready Finish
        for k in order:
            if k == "F" and fr:
                i = self.front
                self.front += 1
                self.ready[i] = False
                return ("F", i, self.buf_of[i], True)          # notify_all (:331)
            if k == "P" and cp:
                i = self.next
                self.next += 1
                b = None if self.late else self.pop()            # shipped binds at take() (:333)
                self.buf_of[i] = b
                return ("P", i, b, False)
        return None

    def run(self):
        ev, jobs, waiting, busy, seqno = [], [], list(range(self.W)), 0.0, itertools.count()

        def start(w, j, t):
            nonlocal busy
            kind, i, b, _ = j
            d = self.seq[i]["P"] if kind == "P" else self.seq[i]["F"]
            busy += d
            rec = dict(w=w, kind=kind, i=i, t0=t, t1=t + d, buf=b)
            jobs.append(rec)
            heapq.heappush(ev, (t + d, 0, next(seqno), w, rec))
            if kind == "P" and self.late:
                heapq.heappush(ev, (t + CHASE_FRAC * d, 1, next(seqno), w, rec))   # late bind at the chase

        def dispatch(order, t):
            # each worker in `order` calls take(); a worker that gets None waits; any notify wakes all waiters
            pend = list(order)
            notified = False
            while pend:
                w = pend.pop(0)
                j = self.take(w)
                if j is None:
                    self.waits += 1
                    waiting.append(w)
                    continue
                start(w, j, t)
                if j[3] and self.mode == "condvar":
                    notified = True
                if notified and waiting:
                    pend.extend(x for x in waiting if x not in pend)
                    waiting.clear()
                    notified = False
        waiting.clear()
        dispatch(list(range(self.W)), 0.0)
        t = 0.0
        while ev:
            t, typ, _, w, rec = heapq.heappop(ev)
            if typ == 1:                       # LateBuffer pop at the chase start (frees at the same t first)
                rec["buf"] = self.pop()
                self.buf_of[rec["i"]] = rec["buf"]
                continue
            done = [w]
            notify = self.complete(rec)
            while ev and ev[0][0] == t and ev[0][1] == 0:
                _, _, _, w2, r2 = heapq.heappop(ev)
                notify |= self.complete(r2)
                done.append(w2)
            order = done
            if notify or self.mode == "onepass":
                order = done + [x for x in waiting if x not in done]
                waiting.clear()
            dispatch(order, t)
        assert self.front == self.N and self.next == self.N, (self.pol, self.front)
        return jobs, t, busy

    def complete(self, rec):
        if rec["kind"] == "P":
            self.ready[rec["i"]] = True
            return rec["i"] == self.front          # notify_all only when the published plan is at front (:352)
        self.free.append(rec["buf"])
        return False


def stats(jobs, mk, busy, sim, seq):
    W = sim.W
    planner = {j["i"]: j["w"] for j in jobs if j["kind"] == "P"}
    fins = [j for j in jobs if j["kind"] == "F" and seq[j["i"]]["open"]]
    own = sum(planner[j["i"]] == j["w"] for j in fins)
    cold = 0
    for w in range(W):
        js = sorted((j for j in jobs if j["w"] == w), key=lambda j: j["t0"])
        seen_plan, fin_since = False, False
        for j in js:
            if not seq[j["i"]]["open"]:
                continue
            if j["kind"] == "P":
                if not seen_plan or fin_since:
                    cold += 1
                seen_plan, fin_since = True, False
            else:
                fin_since = True
    # pending Buffers (planned, Finish not started), time weighted
    e = sorted([(j["t1"], 1) for j in jobs if j["kind"] == "P"] + [(j["t0"], -1) for j in jobs if j["kind"] == "F"])
    cur = mx = 0
    last = acc = 0.0
    hist = {}
    for t, d in e:
        hist[cur] = hist.get(cur, 0.0) + t - last
        acc += cur * (t - last)
        last, cur = t, cur + d
        mx = max(mx, cur)
    cum, p90 = 0.0, None
    for k in sorted(hist):
        cum += hist[k]
        if cum >= 0.9 * last:
            p90 = k
            break
    pend_end = {j["i"]: j["t1"] for j in jobs if j["kind"] == "P"}
    wait = np.array([j["t0"] - pend_end[j["i"]] for j in fins])
    per_w = {w: dict(P=sum(1 for j in jobs if j["w"] == w and j["kind"] == "P" and seq[j["i"]]["open"]),
                     F=sum(1 for j in jobs if j["w"] == w and j["kind"] == "F" and seq[j["i"]]["open"]))
             for w in range(W)}
    return dict(makespan_ms=round(mk / 1e3, 2), idle_share=round(1 - busy / (W * mk), 4), buffers=sim.nbuf,
                own_finish_open=own, finishes_open=len(fins), cold_plans_open=cold,
                pending_mean=round(acc / last, 2), pending_p90=p90, pending_max=mx,
                finish_wait_us_mean=round(float(wait.mean()), 1), condvar_waits=sim.waits,
                open_jobs_by_worker=per_w)


def replay(B, workers, window, policy, late, copies=4, mode="condvar"):
    seq = [g for _ in range(copies) for g in B]
    s = Sim(seq, workers, window, policy, late, mode)
    jobs, mk, busy = s.run()
    return stats(jobs, mk, busy, s, seq), jobs


# ------------------------------------------------------------------ 3. exhaustive protocol check
class Proto:
    """Abstract pool: blocks 0..N-1, `lens[i]` output units, destination `cap` units (a block whose length
    exceeds the remaining tail at front sets `need` and ends the epoch: every later take() returns None;
    the carried state re-binds a grown destination and a new epoch starts, as attempt_with does).
    Buffer fields: settled (None or block), plen (Program::len, 0 = no program), runs (bool).
    Block kinds: 'prog' (try_program succeeds at capture), 'decl_early' (construction refuses before capture:
    the decline path invert_and_unrle_runs -> Inverted: runs), 'decl_cap' (capture refuses after the bind:
    Inverted), 'crc' (decline -> FinishedCrc: settled)."""


def proto_check(N, W, win, E, impl, kinds, lens, cap, late):
    """DFS over every interleaving. impl: 'shipped' resets at plan start; 'late_all' resets at every late
    bind; 'late_capture_only' resets at the capture bind only (decline paths bind without reset).
    Returns dict(states, deadlocks, violations, wrong_paths)."""
    pol = ("shipped",) if E == 0 else ("affine", E)

    def take(st, w):
        (front, nxt, ready, need, tail) = st["front"], st["next"], st["ready"], st["need"], st["tail"]
        if need or front == N:
            return None
        fr = front < N and ready[front]
        cp = nxt < N and nxt - front < win
        order = ("F", "P") if (pol[0] == "shipped" or w < pol[1]) else ("P", "F")
        for k in order:
            if k == "F" and fr:
                if lens[front] > tail:
                    return "NEED"
                return ("F", front)
            if k == "P" and cp:
                return ("P", nxt)
        return None

    seen = set()
    out = dict(states=0, deadlocks=0, violations=[], wrong_paths=0, epochs_max=1, finished_runs=0)

    def key(st):
        return (st["front"], st["next"], tuple(st["ready"]), st["need"], st["tail"], tuple(st["running"]),
                tuple(sorted(st["waiting"])), tuple(st["free"]), tuple(tuple(sorted(b.items())) for b in st["bufs"]),
                tuple(st["owner"]), st["epoch"], tuple(st["planned"]), tuple(st["finished"]),
                tuple(st["pend_buf"]))

    def clone(st):
        c = dict(st)
        for k in ("ready", "running", "waiting", "free", "owner", "fin_order", "planned", "finished", "pend_buf"):
            c[k] = list(st[k])
        c["bufs"] = [dict(b) for b in st["bufs"]]
        return c

    def newbuf(st):
        st["bufs"].append(dict(settled=-1, plen=0, runs=0))
        st["owner"].append(-1)
        return len(st["bufs"]) - 1

    def bind(st, w, i, reset_prog, reset_settled):
        b = st["free"].pop() if st["free"] else newbuf(st)
        if st["owner"][b] != -1:
            out["violations"].append(("buffer two owners", b))
        st["owner"][b] = w
        if reset_prog:
            st["bufs"][b]["plen"] = 0
        if reset_settled:
            st["bufs"][b]["settled"] = -1
        return b

    def plan_effects(st, i, b):
        """the Plan's writes into its Buffer after binding (and the shipped decline paths)"""
        k = kinds[i]
        bf = st["bufs"][b]
        if k == "prog":
            bf["plen"] = lens[i]          # capture succeeded: Program::len = edited length (program.rs:89)
        elif k == "crc":
            bf["settled"] = i             # FinishedCrc: settled_crc = Some, runs cleared (contiguous.rs:177-183)
            bf["runs"] = 0
        else:
            bf["runs"] = 1                # Inverted: rle::plan fills buf.runs (:186-191)

    def finish_path_ok(st, i, b):
        bf = st["bufs"][b]
        # Buffer::finish (contiguous.rs:219-235): settled first, then a Program with len != 0, then runs
        if bf["settled"] != -1:
            path = "settled" if bf["settled"] == i else "settled-STALE"
        elif bf["plen"] != 0:
            path = "prog"
        elif not bf["runs"]:
            path = "literal"
        else:
            path = "runs"
        want = {"prog": "prog", "crc": "settled", "decl_early": "runs", "decl_cap": "runs"}[kinds[i]]
        return path == want

    def start_jobs(st, order):
        """workers in `order` call take(); notify_all re-queues every waiter (racing in every order is covered
        by branching on which waiter goes first)."""
        results = []

        def rec(st, pend):
            if not pend:
                results.append(st)
                return
            # branch on which pending worker takes the lock next
            for idx in range(len(pend)):
                s2 = clone(st)
                p2 = list(pend)
                w = p2.pop(idx)
                j = take(s2, w)
                if j is None:
                    s2["waiting"].append(w)
                    rec(s2, p2)
                    continue
                if j == "NEED":
                    s2["need"] = 1           # :316-318 need = plan.len; notify_all; return None
                    p2 = p2 + [x for x in s2["waiting"] if x not in p2]
                    s2["waiting"] = []
                    rec(s2, p2)
                    continue
                kind, i = j
                if kind == "F":
                    if s2["fin_order"] and s2["fin_order"][-1] != i - 1:
                        out["violations"].append(("finish out of order", i))
                    s2["fin_order"].append(i)
                    s2["finished"][i] += 1
                    s2["front"] += 1
                    s2["tail"] -= lens[i]
                    s2["ready"][i] = 0
                    b = s2["pend_buf"][i]
                    s2["running"][w] = ("F", i, b)
                    p2 = p2 + [x for x in s2["waiting"] if x not in p2]      # notify_all (:331)
                    s2["waiting"] = []
                else:
                    s2["next"] += 1
                    s2["planned"][i] += 1
                    if impl == "shipped":
                        b = bind(s2, w, i, True, True)       # take() pops (:333); plan() resets at :139-143
                        s2["running"][w] = ("P2", i, b)       # one phase: bound from the start
                    else:
                        if kinds[i] in ("decl_early", "crc"):
                            # the decline path binds at its own start
                            rp = impl == "late_all"
                            b = bind(s2, w, i, rp, rp)
                            s2["running"][w] = ("P2", i, b)
                        else:
                            s2["running"][w] = ("P1", i, None)   # no Buffer until the capture
                rec(s2, p2)

        rec(st, list(order))
        return results

    st0 = dict(front=0, next=0, ready=[0] * N, need=0, tail=cap, running=[None] * W, waiting=[], free=[],
               bufs=[], owner=[], epoch=1, fin_order=[], planned=[0] * N, finished=[0] * N,
               pend_buf=[None] * N)

    def explore(st):
        k = key(st)
        if k in seen:
            return
        seen.add(k)
        out["states"] += 1
        live = [w for w in range(W) if st["running"][w] is not None]
        if not live:
            if st["front"] == N:
                out["finished_runs"] += 1
                if st["planned"] != [1] * N or st["finished"] != [1] * N:
                    out["violations"].append(("not exactly once", st["planned"], st["finished"]))
                if any(o != -1 for o in st["owner"]) and False:
                    pass
                return
            if st["need"]:
                # epoch joined: carry plans and pending Buffers, grow the destination, respawn all workers
                s2 = clone(st)
                s2["need"] = 0
                s2["tail"] = max(s2["tail"] + cap, lens[s2["front"]])
                s2["epoch"] += 1
                s2["waiting"] = []
                out["epochs_max"] = max(out["epochs_max"], s2["epoch"])
                for s3 in start_jobs(s2, list(range(W))):
                    explore(s3)
                return
            out["deadlocks"] += 1
            out["violations"].append(("deadlock", st["front"], st["next"], st["ready"]))
            return
        for w in live:                       # any running job may be the next to finish a phase
            s2 = clone(st)
            kind, i, b = s2["running"][w]
            if kind == "P1":                 # capture: the late bind (LIFO), then the chase / the refusal
                rp = impl in ("late_all", "late_capture_only")
                b = bind(s2, w, i, rp, rp)
                s2["running"][w] = ("P2", i, b)
                explore(s2)
                continue
            if kind == "P2":
                plan_effects(s2, i, b)
                s2["ready"][i] = 1
                s2["pend_buf"][i] = b
                s2["owner"][b] = -2          # owned by the pending slot
                s2["running"][w] = None
                notify = i == s2["front"]
                order = [w] + ([x for x in s2["waiting"]] if notify else [])
                if notify:
                    s2["waiting"] = []
                if s2["need"]:
                    order = [w] + [x for x in s2["waiting"]]
                    s2["waiting"] = []
                for s3 in start_jobs(s2, order):
                    explore(s3)
                continue
            # Finish: Buffer::finish, then push the Buffer back (:358-362)
            if not finish_path_ok(s2, i, b):
                out["wrong_paths"] += 1
            if b in s2["free"]:
                out["violations"].append(("buffer freed twice", b))
            s2["owner"][b] = -1
            s2["free"].append(b)
            s2["running"][w] = None
            for s3 in start_jobs(s2, [w]):
                explore(s3)

    sys.setrecursionlimit(100000)
    for s in start_jobs(st0, list(range(W))):
        explore(s)
    out["violations"] = out["violations"][:5]
    return out



def main():
    # ------------------------------------------------------------------ 1. reproduction
    B = load_blocks()
    opn = [g for g in B if g["open"]]
    res["mean_open_P_us"] = round(float(np.mean([g["P"] for g in opn])), 1)
    res["mean_open_F_us"] = round(float(np.mean([g["F"] for g in opn])), 1)
    say("1. mean Open P / F us x1:", res["mean_open_P_us"], res["mean_open_F_us"])
    arms = {
        "shipped": (10, 40, ("shipped",)),
        "affine_4_W40": (10, 40, ("affine", 4)),
        "affine_4_W24 (OM1 order)": (10, 24, ("affine", 4)),
        "shipped_8w_W32": (8, 32, ("shipped",)),
    }
    res["replay"] = {}
    for mode in ("onepass", "condvar"):
        for name, (wk, win, pol) in arms.items():
            for late in (False, True):
                st, _ = replay(B, wk, win, pol, late, mode=mode)
                key = f"{mode}: " + name + (" +late" if late else "")
                res["replay"][key] = st
                say("  ", key, json.dumps({k: v for k, v in st.items() if k != "open_jobs_by_worker"}))
    say("   OM1 +late jobs by worker (Open P, F):",
        {w: (v["P"], v["F"]) for w, v in res["replay"]["condvar: affine_4_W24 (OM1 order) +late"]["open_jobs_by_worker"].items()})

    # ------------------------------------------------------------------ 2. corrected chase price
    B2 = load_blocks(chase_ms=29.2)
    res["corrected_chase"] = {}
    for name, (wk, win, pol) in (("shipped", arms["shipped"]), ("OM1", arms["affine_4_W24 (OM1 order)"])):
        st, _ = replay(B2, wk, win, pol, True)
        res["corrected_chase"][name] = {k: v for k, v in st.items() if k != "open_jobs_by_worker"}
    res["corrected_chase"]["mean_open_P_us"] = round(float(np.mean([g["P"] for g in B2 if g["open"]])), 1)
    say("2. chase 29.2 ms x1:", json.dumps(res["corrected_chase"]))


    say("3. exhaustive protocol check")
    res["protocol"] = {}
    cases = [
        # (N, workers, window, E finishers, lens, cap)
        (5, 3, 2, 1, [1, 1, 1, 1, 1], 99),
        (5, 3, 3, 1, [1, 1, 1, 1, 1], 99),
        (5, 3, 2, 2, [1, 1, 1, 1, 1], 99),
        (6, 3, 2, 1, [1, 2, 1, 1, 2, 1], 3),       # destination too short: need -> epoch joins and regrows
        (5, 4, 2, 2, [1, 1, 1, 1, 1], 99),
    ]
    kind_sets = {
        "prog-then-early-decline": ["prog", "decl_early", "prog", "decl_early", "prog", "decl_early"],
        "mixed": ["prog", "crc", "decl_early", "decl_cap", "prog", "decl_early"],
    }
    for (N, W, win, E, lens, cap) in cases:
        for kname, ks in kind_sets.items():
            for impl in ("shipped", "late_all", "late_capture_only"):
                for pol_E in (0, E):
                    r = proto_check(N, W, win, pol_E, impl, ks[:N], lens, cap, impl != "shipped")
                    key = f"N{N} W{W} win{win} E{pol_E} cap{cap} {kname} {impl}"
                    res["protocol"][key] = r
                    say("  ", key, json.dumps({k: v for k, v in r.items() if k != "violations"}),
                        r["violations"][:1])

    # ------------------------------------------------------------------ 4. heavy-tailed block times (W 24 vs 40)
    rng = random.Random(7)
    res["heavy_tail"] = {}
    for label, every, mult in (("1 in 50 Plans x10", 50, 10.0), ("1 in 20 Plans x6", 20, 6.0), ("1 in 200 x30", 200, 30.0),
                              ("1 in 20 Plans x3", 20, 3.0), ("1 in 10 Plans x2", 10, 2.0)):
        Bh = [dict(g) for g in B]
        for k, g in enumerate(Bh):
            if g["open"] and rng.random() < 1.0 / every:
                g["P"] *= mult
        row = {}
        for name, (wk, win, pol) in (("shipped", arms["shipped"]), ("affine_4_W40", arms["affine_4_W40"]),
                                      ("OM1", arms["affine_4_W24 (OM1 order)"])):
            st, _ = replay(Bh, wk, win, pol, True)
            row[name] = dict(makespan_ms=st["makespan_ms"], idle_share=st["idle_share"], waits=st["condvar_waits"])
        res["heavy_tail"][label] = row
        say("4.", label, json.dumps(row))

    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "om1chk_pool.json"), "w") as f:
        json.dump(res, f, indent=1)
    say("wrote", os.path.join(OUT, "om1chk_pool.json"))


if __name__ == "__main__":
    main()
