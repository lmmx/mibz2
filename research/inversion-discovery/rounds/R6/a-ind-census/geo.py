"""R6 a-ind-census, part 2: cell-step induction schedules on the r-run exchange, with head tracking.

Python port of docs/journal/monodromy/2026-11-10-rauzy-veech/schedules_geo.rs.txt (Geo): the r-run
exchange LF (top = L-runs in row order, bottom = F-intervals), one-cell right-handed Rauzy steps at any
coincidence (a row ending both a top and a bottom interval), rows never renumbered (a removed cell is a hole
in both tilings). Every step removes the rows [c - mu, c) of one cell from the residual set.

Head tracking (this round): H = run starts. The Phi-stretch of head h (psi-orbit h .. pi_H(h)) is FIXED
(readable as marks on one excursion) at the first step after which none of its interior rows
psi^1(h)..psi^{d-1}(h) is residual (a-ind-census.md, fixation lemma). rem[row] = step that removed it.

Policies
  right   : rightmost coincidence (right-end Rauzy order; Zorich batches counted on it)
  fl      : reducing (free) steps wherever ready, else the largest cell (MONODROMY's 1.279 r order)
  tfl     : HEAD-AWARE: only cells holding a non-head row; reducing first, else largest such cell;
            forced (head-only) step only if none exists. Stops when no non-head row is residual.
  tfr     : head-aware, reducing first, else rightmost eligible coincidence
  tl      : head-aware, largest eligible cell (no free-first)
  tr      : head-aware, rightmost eligible coincidence
  tflh    : as tfl, but head-only REDUCING steps are also taken (they cost a step, may unlock free steps)
Variant X = H u Tails (tails = last row of each run) via '--tails': a row is "needed out" iff it is neither a
head nor a tail.

Verification (oracles): full schedules check steps == floor + not_reducing and that the final word is the
rotation of T at the final point; target schedules check, for every residual letter, LF^len maps its domain
onto its image (sa arithmetic), that each image is the previous residual point in text order (first return),
that the word hash equals the text hash, and that no needed-out row is residual.
usage: python3 geo.py [--tails] POLICY[,POLICY..] id [id ...]   -> one JSON line per (block, policy)
"""
from __future__ import annotations

import heapq
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

M61 = (1 << 61) - 1
BASE = 0x1F3D5B792468ACE1 % M61
BIG = 1 << 40
FRACS = [0.254, 0.3, 0.42, 0.465, 0.488, 0.593, 0.70, 0.827, 1.0, 1.22, 1.5]


class Geo:
    def __init__(self, lam, byte):
        r = len(lam)
        cnt = [0] * 257
        for w, c in zip(lam, byte):
            cnt[c + 1] += w
        for k in range(256):
            cnt[k + 1] += cnt[k]
        self.ts = [0] * r
        self.bs = [0] * r
        self.lam = list(lam)
        self.ln = [1] * r
        self.hash = [c + 1 for c in byte]
        self.top_end = {}
        self.bot_end = {}
        x = 0
        for i in range(r):
            self.ts[i] = x
            x += lam[i]
            self.top_end[x] = i
            c = byte[i]
            self.bs[i] = cnt[c]
            cnt[c] += lam[i]
            self.bot_end[cnt[c]] = i
        self.left = r
        self.steps = 0
        self.not_reducing = 0
        self.equal = 0
        self.fresh = []

    def at(self, c):
        a = self.top_end.get(c)
        if a is None:
            return None
        b = self.bot_end.get(c)
        if b is None or a == b:
            return None
        return a, b

    def cell(self, c):
        ab = self.at(c)
        if ab is None:
            return None
        la, lb = self.lam[ab[0]], self.lam[ab[1]]
        return la if la < lb else lb

    def reducing(self, c):
        a, b = self.at(c)
        la, lb = self.lam[a], self.lam[b]
        if la > lb:
            return (self.bs[a] + la - lb) in self.top_end
        if la < lb:
            return (self.ts[b] + lb - la) in self.bot_end
        return True

    def landing(self, c):
        a, b = self.at(c)
        la, lb = self.lam[a], self.lam[b]
        if la > lb:
            return self.bs[a] + la - lb
        if la < lb:
            return self.ts[b] + lb - la
        return None

    def step(self, c):
        """returns (mu, kind, winner)"""
        a, b = self.at(c)
        la, lb = self.lam[a], self.lam[b]
        h = (self.hash[a] * pow(BASE, self.ln[b], M61) + self.hash[b]) % M61
        nl = self.ln[a] + self.ln[b]
        self.steps += 1
        te, be = self.top_end, self.bot_end
        if la > lb:
            self.hash[b] = h
            self.ln[b] = nl
            del te[c]
            del be[c]
            te[c - lb] = a
            p = self.bs[a] + la - lb
            if p not in te:
                self.not_reducing += 1
            self.lam[a] = la - lb
            self.bs[b] = p
            be[p + lb] = b
            be[p] = a
            self.fresh = [c - lb, p, p + lb]
            return lb, 0, a
        if la < lb:
            self.hash[a] = h
            self.ln[a] = nl
            del te[c]
            del be[c]
            be[c - la] = b
            p = self.ts[b] + lb - la
            if p not in be:
                self.not_reducing += 1
            self.lam[b] = lb - la
            self.ts[a] = p
            te[p + la] = a
            te[p] = b
            self.fresh = [c - la, p, p + la]
            return la, 1, b
        self.hash[b] = h
        self.ln[b] = nl
        self.left -= 1
        self.equal += 1
        del te[c]
        del be[c]
        self.bs[b] = self.bs[a]
        be[self.bs[a] + la] = b
        self.fresh = [c - la, self.bs[a] + la]
        return la, 2, b


def run_policy(blk, policy, need_out, rem):
    """need_out: bool array, rows that must leave the residual set for the target (non-heads, or non-boundary)"""
    st, ln, by = blk.runs()
    g = Geo(ln.tolist(), by.tolist())
    n = blk.n
    nopre = np.concatenate(([0], np.cumsum(need_out))).tolist()
    target = policy.startswith("t")
    take_head_free = policy == "tflh"
    base = {"tfl": "fl", "tflh": "fl", "tfr": "fr", "tl": "l", "tr": "r"}.get(policy, policy)
    if base == "right":
        base = "r"
    free_first = base in ("fl", "fr")
    largest = base in ("fl", "l")
    bounds0 = len(set(g.top_end) | set(g.bot_end))
    floor = bounds0 - 1
    coin = set(c for c in g.top_end if g.at(c) is not None)
    heapE, heapI = [], []          # eligible / ineligible (head-only) selection heaps

    def elig(c, mu):
        return (nopre[c] - nopre[c - mu]) > 0 if target else True

    def push(c):
        mu = g.cell(c)
        e = elig(c, mu)
        key = (-mu, -c) if largest else (-c,)
        heapq.heappush(heapE if e else heapI, (key, c, mu))

    for c in coin:
        push(c)
    ready = list(coin) if free_first else []
    waiting = {}
    left_out = int(need_out.sum())
    forced = 0
    paid = 0
    head_only_free = 0
    batches = 0
    last = None
    t0 = time.time()

    def pop_heap(hp):
        while hp:
            key, c, mu = heapq.heappop(hp)
            if g.cell(c) == mu:      # still a coincidence with the same cell
                return c
        return None

    while (left_out > 0) if target else (g.left > 1):
        pick = None
        if free_first:
            while ready:
                c = ready.pop()
                if g.at(c) is None:
                    continue
                mu = g.cell(c)
                if g.reducing(c):
                    if elig(c, mu):
                        pick = c
                        break
                    if take_head_free:
                        pick = c
                        head_only_free += 1
                        break
                    continue           # head-only free cell: not needed; it returns via fresh if it changes
                p = g.landing(c)
                waiting.setdefault(p, []).append(c)
        if pick is None:
            paid += 1
            pick = pop_heap(heapE)
            if pick is None:
                pick = pop_heap(heapI)
                forced += 1
                if pick is None:
                    raise RuntimeError("no coincidence left")
        mu, kind, win = g.step(pick)
        k = g.steps
        if kind == 2 or (kind, win) != last:
            batches += 1
        last = None if kind == 2 else (kind, win)
        rem[pick - mu:pick] = k
        left_out -= nopre[pick] - nopre[pick - mu]
        coin.discard(pick)
        for p in g.fresh:
            if g.at(p) is not None:
                coin.add(p)
                if free_first:
                    ready.append(p)
                push(p)
            else:
                coin.discard(p)
            if free_first:
                v = waiting.pop(p, None)
                if v:
                    ready.extend(v)
    secs = round(time.time() - t0, 1)
    res = dict(policy=policy, steps=g.steps, not_reducing=g.not_reducing, equal=g.equal, floor=floor,
               bounds0=bounds0, letters_left=g.left, forced=forced, paid=paid, head_only_free=head_only_free,
               zorich_batches=batches, secs=secs)
    if not target:
        assert g.steps == floor + g.not_reducing, (g.steps, floor, g.not_reducing)
    return g, res


def text_hash_ok(blk, g, Tpre, pwn):
    """every residual letter's word == text segment (cyclic) ending before its domain point"""
    n = blk.n
    sa = blk.sa
    bad = 0
    for a in set(g.top_end.values()):
        z = g.ts[a]
        img = g.bs[a]
        s = int(sa[img])
        L = g.ln[a]
        e = s + L
        if e <= n:
            h = (Tpre[e] - Tpre[s] * pow(BASE, L, M61)) % M61
        else:
            h1 = (Tpre[n] - Tpre[s] * pow(BASE, n - s, M61)) % M61
            e2 = e - n
            h = (h1 * pow(BASE, e2, M61) + Tpre[e2]) % M61
        if h != g.hash[a]:
            bad += 1
        if (int(sa[z]) - L - s) % n != 0:
            bad += 1
    return bad


def verify_target(blk, g, need_out):
    n = blk.n
    sa = blk.sa.astype(np.int64)
    letters = sorted(set(g.top_end.values()), key=lambda a: g.ts[a])
    dom = np.concatenate([np.arange(g.ts[a], g.ts[a] + g.lam[a]) for a in letters])
    img = np.concatenate([np.arange(g.bs[a], g.bs[a] + g.lam[a]) for a in letters])
    L = np.concatenate([np.full(g.lam[a], g.ln[a]) for a in letters])
    ok = {}
    ok["dom_eq_img_set"] = bool(np.array_equal(np.sort(dom), np.sort(img)))
    ok["sa_arith"] = bool(np.all((sa[dom] - L - sa[img]) % n == 0))
    # first return: image(z) is the previous residual point in text order
    pos = sa[dom]
    o = np.argsort(pos)
    prev_row = np.roll(dom[o], 1)
    img_o = img[o]
    ok["first_return"] = bool(np.array_equal(prev_row, img_o))
    ok["no_needed_left"] = bool(not need_out[dom].any())
    ok["residual"] = int(len(dom))
    return ok


def fixation(blk, H, rem, final_step):
    """per-stretch fixation step = max rem over interior rows (rows never removed -> final_step)"""
    n = blk.n
    isa = blk.isa()
    rows = isa                                   # rows in text order
    hpos = np.flatnonzero(H[rows])
    t0 = hpos[0]
    rows = np.roll(rows, -t0)
    hpos = hpos - t0
    rr = rem[rows].astype(np.int64)
    rr[rr >= BIG] = final_step
    rr[H[rows]] = -1                             # heads are not interior
    fix = np.maximum.reduceat(rr, hpos)
    d = np.diff(np.append(hpos, n))
    fix[d == 1] = 0
    fix = np.maximum(fix, 0)
    return fix, d


def summarise(fix, d, r):
    out = {}
    m2 = d >= 2
    for f in FRACS:
        s = f * r
        out[f"fixed@{f}r"] = [round(float((fix <= s).mean()), 4), round(float((fix[m2] <= s).mean()), 4),
                             round(float(d[fix <= s].sum() / d.sum()), 4)]
    q = np.quantile(fix[m2], [0.5, 0.9, 0.99, 1.0]) / r
    out["q50_90_99_100_over_r"] = [round(float(x), 4) for x in q]
    return out


def main(argv):
    tails = False
    if argv and argv[0] == "--tails":
        tails = True
        argv = argv[1:]
    pols = argv[0].split(",")
    for a in argv[1:]:
        i = int(a)
        blk = B.load(i)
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
        Tpre = None
        for pol in pols:
            t0 = time.time()
            rem = np.full(n, BIG, np.int64)
            g, res = run_policy(blk, pol, need_out, rem)
            res.update(block=i, n=n, r=r, tails=tails, steps_over_r=round(res["steps"] / r, 4),
                       floor_over_r=round(res["floor"] / r, 4))
            fix, d = fixation(blk, H, rem, g.steps + 1)
            res["fix"] = summarise(fix, d, r)
            res["fix_all_step_over_r"] = round(float(fix.max()) / r, 4)
            if Tpre is None:
                T = blk.T.tolist()
                Tpre = [0] * (n + 1)
                acc = 0
                for j in range(n):
                    acc = (acc * BASE + T[j] + 1) % M61
                    Tpre[j + 1] = acc
            res["hash_bad"] = text_hash_ok(blk, g, Tpre, None)
            if pol.startswith("t"):
                res["verify"] = verify_target(blk, g, need_out)
                res["residual_heads"] = res["verify"]["residual"]
            res["secs_total"] = round(time.time() - t0, 1)
            print(json.dumps(res), flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
