"""R6 a-ind-census, part 3: sharper head-aware cell-step orders (the 'cheapest ORDER' search).

Potential (proved in a-ind-census.md): Phi = #overlay cells holding a needed residual row. An eligible step
(cell holds a needed row) lowers Phi by exactly 1 unless its landing p splits a needed overlay cell into two
parts that BOTH hold needed rows (+1); a head-only step never lowers Phi. So steps >= Phi0 = N2, with
equality iff every step is eligible and target-reducing. Policies (all stop when no needed row is residual):
  tfs  : tfl of geo.py (reducing-first, else largest eligible cell) + SMART forced steps: when no eligible
         coincidence exists, step a coincidence at an end of a letter that still holds needed rows
  tfx  : target-reducing first (Phi -1 exactly: boundary landing OR needed rows on one side of p only),
         else largest eligible cell, smart forced
  tfxs : as tfx, but among target-reducing steps prefer the smallest cell (keeps large cells for later)
needed = non-heads (default) or non-(head or tail) with --tails.
usage: python3 geo2.py [--tails] POLICY[,POLICY..] id [id ...]
"""
from __future__ import annotations

import heapq
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R6/a-ind-census")
import geo as G  # noqa: E402


class Geo2(G.Geo):
    def __init__(self, lam, byte, n):
        super().__init__(lam, byte)
        self.topB = np.zeros(n + 2, bool)
        self.botB = np.zeros(n + 2, bool)
        self.topB[list(self.top_end)] = True
        self.botB[list(self.bot_end)] = True
        self.alive = [True] * len(lam)

    def step(self, c):
        a, b = self.at(c)
        la, lb = self.lam[a], self.lam[b]
        out = super().step(c)
        tb, bb = self.topB, self.botB
        tb[c] = False
        bb[c] = False
        if la > lb:
            tb[c - lb] = True
            bb[self.bs[b]] = True
        elif la < lb:
            bb[c - la] = True
            tb[self.ts[a]] = True
        else:
            self.alive[a] = False      # equal step: letter a is absorbed by b (its rows leave)
        return out


def pred(arr, lo, x):
    """largest q in [lo, x) with arr[q] (q > lo), else lo"""
    w = 16
    while True:
        s = max(lo + 1, x - w)
        if s >= x:
            return lo
        z = np.flatnonzero(arr[s:x])
        if len(z):
            return s + int(z[-1])
        if s == lo + 1:
            return lo
        w *= 8


def succ(arr, x, hi):
    """smallest q in (x, hi) with arr[q], else hi"""
    w = 16
    while True:
        e = min(hi, x + 1 + w)
        if e <= x + 1:
            return hi
        z = np.flatnonzero(arr[x + 1:e])
        if len(z):
            return x + 1 + int(z[0])
        if e == hi:
            return hi
        w *= 8


def run_policy(blk, policy, need_out, rem, need_phase2=None):
    """need_phase2: if given, the run first targets need_out; when no eligible coincidence is left it switches
    to need_phase2 (a superset of needed rows, e.g. non-heads) and continues until none of those is residual."""
    st, ln, by = blk.runs()
    n = blk.n
    g = Geo2(ln.tolist(), by.tolist(), n)
    nopre = np.concatenate(([0], np.cumsum(need_out))).astype(np.int64)
    npl = nopre.tolist()
    cur_need = [need_out]
    floor = len(set(g.top_end) | set(g.bot_end)) - 1
    npl2 = np.concatenate(([0], np.cumsum(need_phase2))).astype(np.int64).tolist() if need_phase2 is not None else None
    left2 = [int(need_phase2.sum()) if need_phase2 is not None else 0]
    phase1_steps = [None]

    NP = [npl]

    def needed(lo, hi):
        a = NP[0]
        return a[hi] - a[lo]

    def cls(c):
        """0: Phi -1 exactly; 1: eligible, Phi net 0 (needed split); 2: head-only"""
        a, b = g.at(c)
        la, lb = g.lam[a], g.lam[b]
        mu = la if la < lb else lb
        if needed(c - mu, c) == 0:
            return 2, mu
        if la == lb:
            return 0, mu
        if la > lb:
            p = g.bs[a] + la - lb
            if g.topB[p]:
                return 0, mu
            lo = pred(g.topB, g.bs[a], p)
            hi = succ(g.topB, p, g.bs[a] + la)
        else:
            p = g.ts[b] + lb - la
            if g.botB[p]:
                return 0, mu
            lo = pred(g.botB, g.ts[b], p)
            hi = succ(g.botB, p, g.ts[b] + lb)
        if needed(lo, p) > 0 and needed(p, hi) > 0:
            return 1, mu
        return 0, mu

    frule = "smart"
    if policy.endswith("_d"):
        frule, policy = "directed", policy[:-2]
    elif policy.endswith("_a"):
        frule, policy = "aligned", policy[:-2]
    elif policy.endswith("_l"):
        frule, policy = "largest", policy[:-2]
    small_first = policy == "tfxs"
    target_red = policy in ("tfx", "tfxs")
    heap = []

    def push(c):
        k, mu = cls(c) if target_red else (None, g.cell(c))
        if not target_red:
            if needed(c - mu, c) == 0:
                k = 2
            else:
                k = 0 if g.reducing(c) else 1
        if k == 0:
            key = (0, mu if small_first else -mu, -c)
        elif k == 1:
            key = (1, -mu, -c)
        else:
            key = (2, -mu, -c)
        heapq.heappush(heap, (key, c))

    for c in list(g.top_end):
        if g.at(c) is not None:
            push(c)
    left_out = int(need_out.sum())
    forced = 0
    cls1 = 0
    smart = 0
    t0 = time.time()
    # letters holding needed rows (top or bottom interval)
    def lneed(x):
        if not g.alive[x]:
            return 0
        return needed(g.ts[x], g.ts[x] + g.lam[x]) + needed(g.bs[x], g.bs[x] + g.lam[x])
    needL = set(x for x in range(len(g.lam)) if lneed(x) > 0)

    while left_out > 0 or (npl2 is not None and phase1_steps[0] is None and left2[0] > 0):
        pick = None
        while heap:
            key, c = heapq.heappop(heap)
            if g.at(c) is None:
                continue
            # lazy re-evaluation
            k2 = key[0]
            if target_red:
                k, mu = cls(c)
            else:
                mu = g.cell(c)
                k = 2 if needed(c - mu, c) == 0 else (0 if g.reducing(c) else 1)
            if k != k2 or abs(key[1]) != mu:
                push(c)
                continue
            if k == 2:
                heapq.heappush(heap, (key, c))
                break
            pick = c
            if k == 1:
                cls1 += 1
            break
        if pick is None and npl2 is not None and phase1_steps[0] is None:
            # switch to phase 2: the wider target; rebuild classes
            phase1_steps[0] = g.steps
            NP[0] = npl2
            cur_need[0] = need_phase2
            left_out = left2[0]
            heap.clear()
            for c in list(g.top_end):
                if g.at(c) is not None:
                    push(c)
            needL = set(x for x in range(len(g.lam)) if lneed(x) > 0)
            if left_out == 0:
                break
            continue
        if pick is None:
            # smart forced: a coincidence at an end of a letter holding needed rows
            forced += 1
            cand = None
            best = None
            for x in (list(needL) if frule != "largest" else []):
                if lneed(x) == 0:
                    needL.discard(x)
                    continue
                if frule == "smart":
                    qs = (g.ts[x] + g.lam[x], g.bs[x] + g.lam[x], g.ts[x], g.bs[x])
                elif frule == "aligned":
                    # a needed row y leaves only at a coincidence = top end of its top letter x = bottom end of
                    # its bottom letter z; shrink whichever of top(x), bot(z) reaches further right
                    u0, u1 = g.ts[x], g.ts[x] + g.lam[x]
                    if needed(u0, u1) == 0:
                        continue
                    yy = u0 + int(np.flatnonzero(cur_need[0][u0:u1])[-1])
                    e1 = u1
                    e2 = succ(g.botB, yy, n + 1)
                    if e1 > e2:
                        qs = (e1, g.bs[x] + g.lam[x])
                    else:
                        z = g.bot_end.get(e2)
                        qs = (e2,) if z is None else (e2, g.ts[z] + g.lam[z])
                else:   # directed: shrink the interval that holds the needed row from its right end
                    qs = []
                    if needed(g.ts[x], g.ts[x] + g.lam[x]) > 0:
                        qs.append(g.ts[x] + g.lam[x])
                    if needed(g.bs[x], g.bs[x] + g.lam[x]) > 0:
                        qs.append(g.bs[x] + g.lam[x])
                for q in qs:
                    if g.at(q) is not None:
                        mu = g.cell(q)
                        if best is None or mu < best:
                            best, cand = mu, q
            if cand is not None:
                smart += 1
                pick = cand
            else:
                while heap:
                    key, c = heapq.heappop(heap)
                    if g.at(c) is not None:
                        pick = c
                        break
                if pick is None:
                    raise RuntimeError("no coincidence left")
        a, b = g.at(pick)
        mu, kind, win = g.step(pick)
        rem[pick - mu:pick] = g.steps
        left_out -= needed(pick - mu, pick)
        if npl2 is not None:
            left2[0] -= npl2[pick] - npl2[pick - mu]
        for x in (a, b):
            if lneed(x) > 0:
                needL.add(x)
            else:
                needL.discard(x)
        for p in g.fresh:
            if g.at(p) is not None:
                push(p)
    res = dict(policy=policy + ("" if frule == "smart" else "_" + frule[0]), steps=g.steps, not_reducing=g.not_reducing, equal=g.equal, floor=floor,
               letters_left=g.left, forced=forced, smart_forced=smart, cls1_steps=cls1, phase1_steps=phase1_steps[0],
               secs=round(time.time() - t0, 1))
    return g, res


def main(argv):
    tails = False
    two = False
    if argv and argv[0] == "--tails":
        tails = True
        argv = argv[1:]
    elif argv and argv[0] == "--tails2":
        tails = two = True
        argv = argv[1:]
    pols = argv[0].split(",")
    for a in argv[1:]:
        i = int(a)
        blk = G.B.load(i)
        n = blk.n
        st, ln, by = blk.runs()
        r = len(st)
        H = np.zeros(n, bool)
        H[st] = True
        need_out = ~H
        if tails:
            Tl = np.zeros(n, bool)
            Tl[st + ln - 1] = True
            need_out = need_out & ~Tl
        for pol in pols:
            rem = np.full(n, G.BIG, np.int64)
            g, res = run_policy(blk, pol, need_out, rem, need_phase2=(~H if two else None))
            res.update(block=i, n=n, r=r, tails=tails, two_phase=two, steps_over_r=round(res["steps"] / r, 4))
            fix, d = G.fixation(blk, H, rem, g.steps + 1)
            res["fix"] = G.summarise(fix, d, r)
            res["verify"] = G.verify_target(blk, g, (~H) if two else need_out)
            print(json.dumps(res), flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
