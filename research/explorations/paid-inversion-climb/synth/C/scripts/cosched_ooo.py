"""Cycle-level window model of one Skylake/Comet Lake core for the chase/Huffman co-schedule.

MODEL, not a measurement (evidence class UNKNOWN for anything it predicts). It exists to price the
window coupling that issue-slot arithmetic ignores. Resources: 4-wide in-order allocate and retire,
ROB 224, unified RS 97, load buffer 72, store buffer 56, 12 L1D fill buffers; ports: 4 ALU (p0156),
of which 2 take shifts/branches (p06), 2 loads (p23), 1 store (p4/p7); oldest-ready-first dispatch;
mov elimination; a mispredicted branch flushes every younger uop when it executes and allocation
resumes REDIRECT cycles later (a squashed load's line request stays in its fill buffer).

Programs are generated from the shipped disassembly of the base arm
(/home/user/scratch/pic/target-default/release/examples/pic_call, origin/master 10ffe9de12b6):
 - chase: run_out_u16_const_bits::<17,12> inner hop = mov(elim), shr, store u16, and, load
   (5 uops; 0x53f40-0x5407b), loop add+jne per step, quantum prologue/epilogue as counted;
 - Huffman: decode_runs_bmi2::<SymBuf> 4-lookup multi-symbol batch (0x45800-0x4591f), 74 uops,
   r15 chain shr->load->shlx = 7 cycles a lookup, refill under the 4th load.
Chase load levels come from cosched_cache.py's LRU replay of a capture block in program order.
"""
import heapq
import json
import pathlib
import sys
from collections import deque

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent

# uop classes
ALU, SH, LD, ST, NOP = 0, 1, 2, 3, 4


class Prog:
    """Append-only uop list. Each uop: cls, srcs (ids), lat, mem (chase-load level or 0), mp flag."""

    def __init__(self):
        self.cls, self.srcs, self.lat, self.lvl, self.mp, self.tag = [], [], [], [], [], []
        self.marks = []          # (uop id, label): run() reports the cycle each retires

    def add(self, cls, srcs=(), lat=1, lvl=0, mp=False, tag=0):
        self.cls.append(cls)
        self.srcs.append(tuple(s for s in srcs if s is not None and s >= 0))
        self.lat.append(lat)
        self.lvl.append(lvl)
        self.mp.append(mp)
        self.tag.append(tag)
        return len(self.cls) - 1


class Core:
    def __init__(self, lat_l1=5, lat_l2=14, lat_l3=70, rob=224, rs=97, lb=72, sb=56, lfb=12,
                 width=4, redirect=16):
        self.p = dict(lat_l1=lat_l1, lat_l2=lat_l2, lat_l3=lat_l3, rob=rob, rs=rs, lb=lb, sb=sb, lfb=lfb,
                      width=width, redirect=redirect)

    def run(self, P, max_cycles=50_000_000):
        p = self.p
        n = len(P.cls)
        cls, srcs, lat, lvl = P.cls, P.srcs, P.lat, P.lvl
        mp = bytearray(1 if x else 0 for x in P.mp)
        cons = [[] for _ in range(n)]
        for i in range(n):
            for s in srcs[i]:
                cons[s].append(i)
        done = bytearray(n)
        inrob = bytearray(n)
        disp = bytearray(n)
        pend = [0] * n
        epoch = [0] * n
        line_ready = {}
        rob = deque()
        rs_n = lb_n = sb_n = 0
        lfb_busy = []
        ready = [[], [], [], []]
        events = []
        alloc = 0
        realloc_at = 0
        cyc = 0
        retired = 0
        sb_release = []
        stats = dict(lfb_full_cycles=0, rob_full_cycles=0, rs_full_cycles=0, flushes=0, squashed=0,
                     alloc_stall_redirect=0)
        W = p["width"]
        markset = {i: k for k, (i, _lab) in enumerate(P.marks)}
        mark_cyc = [None] * len(P.marks)
        while retired < n and cyc < max_cycles:
            # 1. completions due this cycle
            while events and events[0][0] <= cyc:
                _, i, ep = heapq.heappop(events)
                if ep != epoch[i] or not inrob[i] or done[i]:
                    continue
                done[i] = 1
                for c in cons[i]:
                    if inrob[c] and pend[c] > 0:
                        pend[c] -= 1
                        if pend[c] == 0:
                            if cls[c] == NOP:
                                heapq.heappush(events, (cyc, c, epoch[c]))
                            else:
                                heapq.heappush(ready[cls[c]], (c, epoch[c]))
                if mp[i]:
                    mp[i] = 0
                    stats["flushes"] += 1
                    while rob and rob[-1] > i:
                        j = rob.pop()
                        stats["squashed"] += 1
                        if cls[j] != NOP and not disp[j]:
                            rs_n -= 1
                        if cls[j] == LD:
                            lb_n -= 1
                        elif cls[j] == ST:
                            sb_n -= 1
                        inrob[j] = 0
                        done[j] = 0
                        disp[j] = 0
                        epoch[j] += 1
                    alloc = i + 1
                    realloc_at = cyc + p["redirect"]
            # 2. retire in order
            k = 0
            while rob and k < W and done[rob[0]]:
                j = rob.popleft()
                inrob[j] = 0
                retired = j + 1
                if j in markset:
                    mark_cyc[markset[j]] = cyc
                if cls[j] == LD:
                    lb_n -= 1
                elif cls[j] == ST:
                    heapq.heappush(sb_release, cyc + 1)
                k += 1
            while sb_release and sb_release[0] <= cyc:
                heapq.heappop(sb_release)
                sb_n -= 1
            while lfb_busy and lfb_busy[0] <= cyc:
                heapq.heappop(lfb_busy)
            # 3. dispatch, oldest first per class
            alu_left, sh_left, ld_left, st_left = 4, 2, 2, 1
            for c_ in (SH, ALU, LD, ST):
                h = ready[c_]
                deferred = []
                while h:
                    if c_ == SH and (sh_left == 0 or alu_left == 0):
                        break
                    if c_ == ALU and alu_left == 0:
                        break
                    if c_ == LD and ld_left == 0:
                        break
                    if c_ == ST and st_left == 0:
                        break
                    i, ep = heapq.heappop(h)
                    if ep != epoch[i] or not inrob[i] or done[i] or disp[i]:
                        continue
                    if c_ == LD:
                        lv = lvl[i]
                        if lv >= 2:
                            arr = line_ready.get(i)
                            if arr is None:
                                if len(lfb_busy) >= p["lfb"]:
                                    deferred.append((i, ep))
                                    stats["lfb_full_cycles"] += 1
                                    ld_left -= 1
                                    continue
                                l = p["lat_l2"] if lv == 2 else p["lat_l3"]
                                arr = cyc + l
                                line_ready[i] = arr
                                heapq.heappush(lfb_busy, arr)
                            t = arr if arr > cyc + p["lat_l1"] else cyc + p["lat_l1"]
                        else:
                            t = cyc + lat[i]
                        ld_left -= 1
                    else:
                        t = cyc + lat[i]
                        if c_ == SH:
                            sh_left -= 1
                            alu_left -= 1
                        elif c_ == ALU:
                            alu_left -= 1
                        else:
                            st_left -= 1
                    disp[i] = 1
                    rs_n -= 1
                    heapq.heappush(events, (t, i, epoch[i]))
                for d in deferred:
                    heapq.heappush(h, d)
            # 4. allocate in order
            if cyc < realloc_at:
                stats["alloc_stall_redirect"] += 1
            else:
                k = 0
                while alloc < n and k < W:
                    if len(rob) >= p["rob"]:
                        stats["rob_full_cycles"] += 1
                        break
                    c_ = cls[alloc]
                    if c_ != NOP and rs_n >= p["rs"]:
                        stats["rs_full_cycles"] += 1
                        break
                    if c_ == LD and lb_n >= p["lb"]:
                        break
                    if c_ == ST and sb_n >= p["sb"]:
                        break
                    i = alloc
                    rob.append(i)
                    inrob[i] = 1
                    done[i] = 0
                    disp[i] = 0
                    if c_ == LD:
                        lb_n += 1
                    elif c_ == ST:
                        sb_n += 1
                    np_ = 0
                    for s in srcs[i]:
                        if not done[s]:
                            np_ += 1
                    pend[i] = np_
                    if c_ == NOP:
                        if np_ == 0:
                            heapq.heappush(events, (cyc, i, epoch[i]))
                    else:
                        rs_n += 1
                        if np_ == 0:
                            heapq.heappush(ready[c_], (i, epoch[i]))
                    alloc += 1
                    k += 1
            cyc += 1
        stats.update(cycles=cyc, uops=n, marks=[(lab, c) for (_i, lab), c in zip(P.marks, mark_cyc)])
        return stats


def _patch_nop_completion():
    """Eliminated moves: make them ALU with latency 0 (they still allocate, use no RS slot is ignored)."""


# ---------------------------------------------------------------- program builders

class ChaseGen:
    """The shipped 12-lane quantum loop over a level sequence (program order, lane-major per step)."""

    def __init__(self, levels, live, lanes=12, quantum=32, epi_uops=36, mp_per_useful=0.0159, seed=3):
        self.levels, self.live = levels, live
        self.lanes, self.q = lanes, quantum
        self.epi = epi_uops
        self.mp_rate = mp_per_useful
        self.rng = np.random.default_rng(seed)

    def quanta(self):
        return len(self.levels) // (self.lanes * self.q)


def build(levels, live, huff_batches_per_step=0.0, spill_uops=0, drain_only=False, huff_lut_levels=None,
          chase=True, huff_total_batches=None, two_chain=False, lanes=12, quantum=32, epi_uops=36,
          chase_mp_per_useful=0.0159, huff_slow_per_lookup=0.0155, seed=3, step_limit=None,
          batches_per_run=None, boundary_lookups=16, group=1, compact_drain=False, compact_spill_free_lanes=4):
    rng = np.random.default_rng(seed)
    P = Prog()
    st = [-1] * lanes                     # lane state producers
    r12 = -1
    # Huffman state producers
    H = dict(r15=-1, rbx=-1, rsi=-1, r13=-1, r14=-1)
    H2 = dict(r15=-1, rbx=-1, rsi=-1, r13=-1, r14=-1)
    lut_i = [0]
    hb_done = [0]

    def huff_batch(h):
        """One 4-lookup multi-symbol batch (74 uops), chain shr->load->shlx."""
        r15, rbx, rsi, r13, r14 = h["r15"], h["rbx"], h["rsi"], h["r13"], h["r14"]
        P.add(NOP, (rsi,), 0)
        lea = P.add(ALU, (r13,))
        cmpb = P.add(SH, (lea,))
        rbp = P.add(ALU, (r13,))
        for k in range(4):
            lv = 1
            if huff_lut_levels is not None:
                lv = int(huff_lut_levels[lut_i[0] % len(huff_lut_levels)])
                lut_i[0] += 1
            m0 = P.add(NOP, (r15,), 0)
            s = P.add(SH, (m0,))
            ld = P.add(LD, (s,), 5, lvl=(0 if lv == 1 else lv))
            m1 = P.add(NOP, (ld,), 0)
            s2 = P.add(SH, (m1,))
            slow = rng.random() < huff_slow_per_lookup
            P.add(SH, (s2,), 1, mp=slow)                   # je slow (taken rarely)
            if k == 3:
                # refill under the 4th load
                P.add(SH, (rsi,)); P.add(SH, (rsi,))                  # two bounds checks (fused cmp+ja)
                inl = P.add(LD, (rsi,), 5)                            # 8 B of input
                bs = P.add(ALU, (inl,)); bs2 = P.add(ALU, (bs,))      # bswap r64 = 2 uops
                sx = P.add(SH, (bs2, rbx))
                orr = P.add(ALU, (sx, r15))
                a = P.add(ALU, (rbx,))
                b = P.add(SH, (a,)); rsi = P.add(ALU, (rsi, b))
                c = P.add(ALU, (a,)); rbx = P.add(ALU, (c, rbx))
                r14 = P.add(ALU, (r14,))
                P.add(SH, (ld,), 1)                                   # shr ecx, 0x1e ; je below
                r15 = P.add(SH, (orr, ld))
            else:
                r15 = P.add(SH, (r15, ld))
            P.add(NOP, (ld,), 0)
            e = P.add(ALU, (ld,))
            rbx = P.add(ALU, (rbx, e))
            v = P.add(SH, (ld,))
            if k == 3:
                P.add(LD, (), 5)
            P.add(ST, (rbp, v, r14))
            if k == 1 or k == 2:
                r14 = P.add(ALU, (r14, s2))
            if k == 2:
                P.add(ST, (rbp,))
            if k == 0:
                P.add(NOP, (), 0)
        r14 = P.add(ALU, (r14, r13)); r14 = P.add(ALU, (r14,)); r13 = P.add(NOP, (r14,), 0)
        cmp_ = P.add(LD, (), 5)
        P.add(SH, (r14, cmp_))
        h.update(r15=r15, rbx=rbx, rsi=rsi, r13=r13, r14=r14)
        hb_done[0] += 1
        if batches_per_run and hb_done[0] % batches_per_run == 0:
            run_boundary(h)

    def run_boundary(h):
        """Run end: the data-dependent loop exit (mispredicted), single-symbol tail lookups on the r15
        chain, then the next run's set-up (selector, table base, budgets)."""
        r15, rbx, rsi, r13, r14 = h["r15"], h["rbx"], h["rsi"], h["r13"], h["r14"]
        P.add(SH, (rbx, r13), 1, mp=True)
        for k in range(boundary_lookups):
            m0 = P.add(NOP, (r15,), 0)
            s = P.add(SH, (m0,))
            ld = P.add(LD, (s,), 5)
            r15 = P.add(SH, (r15, ld))
            rbx = P.add(ALU, (rbx, ld))
            P.add(SH, (ld,))
            v = P.add(SH, (ld,))
            P.add(ST, (r14, v))
            r14 = P.add(ALU, (r14,))
        sel = P.add(LD, (r13,), 5)
        tb = P.add(LD, (sel,), 5)
        a = tb
        for k in range(12):
            a = P.add(ALU, (a,) if k % 3 == 0 else ())
        P.add(ST, (a,)); P.add(ST, (a,)); P.add(ST, (r14,))
        r13 = P.add(ALU, (r13, sel))
        h.update(r15=r15, rbx=rbx, rsi=rsi, r13=r13, r14=r14)

    def spill(n_uops, srcs):
        out = []
        for k in range(n_uops):
            out.append(P.add(ALU, (srcs[k % len(srcs)],) if srcs else (), 1))
        return out

    nq = len(levels) // (lanes * quantum)
    hop = 0
    acc = 0.0
    steps = 0
    for q in range(nq):
        # prologue: reload lane states (12 loads from the stack)
        qmask = live[hop:hop + lanes * quantum].reshape(quantum, lanes).max(axis=0)
        live_lanes_q = int(qmask.sum())
        in_drain = live_lanes_q < lanes
        run_lane = [bool(qmask[l]) or not (compact_drain and in_drain) for l in range(lanes)]
        if chase:
            for l in range(lanes):
                if run_lane[l]:
                    st[l] = P.add(LD, (st[l],), 5)
            r12 = P.add(ALU, ())
            P.marks.append((r12, ("drain" if in_drain else "full", live_lanes_q)))
        for step in range(quantum):
            if chase:
                for l in range(lanes):
                    lv = int(levels[hop])
                    hop += 1
                    if not run_lane[l]:
                        continue
                    mv = P.add(NOP, (st[l],), 0)
                    sh = P.add(SH, (mv,))
                    P.add(ST, (sh, r12))
                    an = P.add(ALU, (st[l],))
                    st[l] = P.add(LD, (an,), 5, lvl=lv)
                r12 = P.add(ALU, (r12,))
                P.add(SH, (r12,))
            steps += 1
            if huff_batches_per_step > 0 and (not drain_only or in_drain):
                acc += huff_batches_per_step
                if group > 1 and steps % group:
                    continue
                first = True
                while acc >= 1.0 and (huff_total_batches is None or hb_done[0] < huff_total_batches):
                    acc -= 1.0
                    spill_uops_eff = spill_uops
                    if compact_drain and in_drain and live_lanes_q <= compact_spill_free_lanes:
                        spill_uops_eff = 0
                    if spill_uops_eff and first:
                        spill(spill_uops // 2, [st[0]])
                    huff_batch(H)
                    if two_chain:
                        huff_batch(H2)
                    last = not (acc >= 1.0 and (huff_total_batches is None or hb_done[0] < huff_total_batches))
                    if spill_uops_eff and (group == 1 or last):
                        spill(spill_uops - spill_uops // 2, [H["r15"]])
                    if group == 1 and spill_uops:
                        first = True
                    else:
                        first = False
            if step_limit is not None and steps >= step_limit:
                break
        if step_limit is not None and steps >= step_limit:
            break
        if chase:
            # epilogue: store lane states, per-lane bookkeeping (L1 loads/stores, branches)
            for l in range(lanes):
                if run_lane[l]:
                    P.add(ST, (st[l],))
            qlive = live[hop - lanes * quantum:hop].reshape(quantum, lanes).max(axis=0)
            for l in range(lanes):
                if not run_lane[l]:
                    continue
                prev = st[l]
                groups = epi_uops // 4 if qlive[l] else 1
                for k in range(groups):
                    a = P.add(LD, (), 5)
                    b = P.add(ALU, (a, prev))
                    P.add(SH, (b,), 1, mp=bool(rng.random() < chase_mp_per_useful * quantum *
                                                     (live[hop - lanes * quantum:hop].mean() if hop else 1) / (epi_uops // 4)))
                    P.add(ST, (b,))
    # leftover Huffman batches (not hidden) run after the chase, standalone
    if huff_total_batches is not None:
        while hb_done[0] < huff_total_batches:
            huff_batch(H)
    return P, dict(hops=hop, batches=hb_done[0], steps=steps)


def standalone_huff(batches, two_chain=False, lut_levels=None, seed=3):
    rng_lv = np.zeros(1, dtype=np.int8) + 1 if lut_levels is None else lut_levels
    P = Prog()
    levels = np.ones(12 * 32, dtype=np.int8)
    live = np.ones(12 * 32, dtype=np.int8)
    P, info = build(levels, live, huff_batches_per_step=float(batches), chase=False, two_chain=two_chain,
                    huff_lut_levels=lut_levels, step_limit=1, seed=seed)
    return P, info


if __name__ == "__main__":
    print("module: see cosched_run.py")
