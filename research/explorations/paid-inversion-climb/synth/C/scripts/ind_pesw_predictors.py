#!/usr/bin/env python3
"""ind_pesw_predictors.py: how large is the removable kind + empty mispredict pool under predictors
stronger than callgrind's? Build-free screening (UNKNOWN class: models of a predictor, not the i9).

Replays the shipped BM8 step (ind_pesw_check.bm8 semantics) and emits its conditional branches in
program order, one id per source branch: loop (left), loop (failed), range guard, x == y, wx == 0,
wy == 0 (when wx != 0), inline guard m <= 32 / n <= 32 / end <= limit (when both non-empty), aw < bw,
aw > bw (when not lt), the back test of the taken kind. Three predictors run on that stream:
  bimodal : 4096 2-bit counters by branch id (no history): close to the static bias of each branch;
  gshare  : 2^16 2-bit counters indexed by id XOR 16 bits of global history;
  TAGE    : a small TAGE (base bimodal + 6 tagged tables of 2^11 entries, histories 4..128,
            3-bit counters, 2-bit useful counters), a stand-in for a modern core's predictor.
Only the four branches PES-W removes are reported (callgrind on the same blocks: 0.762 b1, 0.833 b51,
0.815 b379 a step; ind_cgbranch.py).

    python3 ind_pesw_predictors.py      # x1 blocks 1, 51, 379 and all 16 captures pooled, ~2 min
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import ind_pesw_check as K  # noqa: E402
from load import blocks, load  # noqa: E402

FLAT_SPACE = K.FLAT_SPACE
IDS = dict(loop=1, failed=2, range=3, self=4, wx0=5, wy0=6, gm=7, gn=8, gend=9, lt=10, gt=11, back=12)
REMOVED = (IDS["wx0"], IDS["wy0"], IDS["lt"], IDS["gt"])


def stream(B):
    """BM8 branch outcomes (id, taken) in program order."""
    prev, nxt, width, word = K.arena_of(B)
    A = K.Arena(prev, nxt, width, word)
    v = K.tape_new(FLAT_SPACE)
    limit = FLAT_SPACE
    out = []
    left, stop, failed = B.n, 256, False
    x, y = A.pv[0][0], A.pv[1][0]
    aw, bw, wx, wy = A.wd[x], A.wd[y], A.wo[x], A.wo[y]
    steps = 0
    while True:
        out.append((IDS["loop"], left != 0))
        if left == 0:
            break
        out.append((IDS["failed"], failed))
        if failed:
            break
        w = min(aw, bw)
        out.append((IDS["range"], False))
        left -= w
        steps += 1
        out.append((IDS["self"], x == y))
        if x == y:
            px, py = A.pv[0][x], A.pv[1][x]
            A.nx[0][px] = 0
            A.nx[1][py] = 0
            x, y = px, py
            aw, bw, wx, wy = A.wd[x], A.wd[y], A.wo[x], A.wo[y]
            continue
        out.append((IDS["wx0"], wx == 0))
        if wx == 0:
            word = wy
        else:
            out.append((IDS["wy0"], wy == 0))
            if wy == 0:
                word = wx
            else:
                m, n = wx >> 19, wy >> 19
                end = stop + m + n
                out.append((IDS["gm"], m > 32))
                ok = m <= 32
                if ok:
                    out.append((IDS["gn"], n > 32))
                    ok = n <= 32
                if ok:
                    out.append((IDS["gend"], end > limit))
                    ok = end <= limit
                if ok:
                    pa, pb = wx & K.FLAT_MASK, wy & K.FLAT_MASK
                    u, t = bytes(v[pa:pa + 32]), bytes(v[pb:pb + 32])
                    v[stop:stop + 32] = u
                    v[stop + m:stop + m + 32] = t
                    word = ((m + n) << 19) | stop
                    stop = end
                else:
                    word, stop, failed = K.put_cold(v, limit, stop, wx, wy)
        lt = aw < bw
        out.append((IDS["lt"], lt))
        if lt:
            px = A.pv[0][x]; A.nx[0][px] = 0; ny = A.nx[0][y]
            A.pv[0][x] = y; A.nx[0][x] = ny; A.nx[0][y] = x; A.pv[0][ny] = x
            A.wd[x] = aw; A.wo[x] = word; bw -= aw
            out.append((IDS["back"], ny == 0))
            if ny == 0:
                wx = word
            else:
                x = px; aw, wx = A.wd[x], A.wo[x]
            continue
        gt = aw > bw
        out.append((IDS["gt"], gt))
        if gt:
            py = A.pv[1][y]; A.nx[1][py] = 0; nx_ = A.nx[1][x]
            A.pv[1][y] = x; A.nx[1][y] = nx_; A.nx[1][x] = y; A.pv[1][nx_] = y
            A.wd[y] = bw; A.wo[y] = word; aw -= bw
            out.append((IDS["back"], nx_ == 0))
            if nx_ == 0:
                wy = word
            else:
                y = py; bw, wy = A.wd[y], A.wo[y]
        else:
            px = A.pv[0][x]; A.nx[0][px] = 0
            py0, ny0 = A.pv[0][y], A.nx[0][y]
            A.pv[0][x] = py0; A.nx[0][x] = ny0; A.nx[0][py0] = x; A.pv[0][ny0] = x
            py1 = A.pv[1][y]; A.nx[1][py1] = 0
            A.wd[x] = aw; A.wo[x] = word
            out.append((IDS["back"], ny0 == 0))
            if ny0 == 0:
                wx = word
            else:
                x = px; aw, wx = A.wd[x], A.wo[x]
            y = py1; bw, wy = A.wd[y], A.wo[y]
    return out, steps


def bimodal(s):
    ctr, miss = {}, {}
    for b, t in s:
        c = ctr.get(b, 1)
        if (c >= 2) != t:
            miss[b] = miss.get(b, 0) + 1
        ctr[b] = min(3, c + 1) if t else max(0, c - 1)
    return miss


def gshare(s, hb=16):
    mask = (1 << hb) - 1
    tab = bytearray([1]) * (1 << hb)
    h, miss = 0, {}
    for b, t in s:
        i = ((b * 0x9E3779B1) ^ h) & mask
        c = tab[i]
        if (c >= 2) != t:
            miss[b] = miss.get(b, 0) + 1
        tab[i] = min(3, c + 1) if t else max(0, c - 1)
        h = ((h << 1) | t) & mask
    return miss


class Tage:
    def __init__(self, hist=(4, 8, 16, 32, 64, 128), logn=11, tagbits=9):
        self.H = hist
        self.n = 1 << logn
        self.logn = logn
        self.tb = tagbits
        self.base = bytearray([1]) * 4096
        self.ctr = [bytearray([3]) * self.n for _ in hist]     # 3-bit, 3/4 = weak
        self.tag = [[0] * self.n for _ in hist]
        self.u = [bytearray(self.n) for _ in hist]
        self.ghist = 0
        self.tick = 0

    def _fold(self, L, bits):
        h = self.ghist & ((1 << L) - 1)
        f = 0
        while h:
            f ^= h & ((1 << bits) - 1)
            h >>= bits
        return f

    def run(self, s):
        miss = {}
        for b, t in s:
            pc = (b * 0x9E3779B1) & 0xFFFFFFFF
            idx = [((pc ^ (pc >> 7) ^ self._fold(L, self.logn) ^ (k * 0x55)) & (self.n - 1))
                   for k, L in enumerate(self.H)]
            tg = [((pc ^ self._fold(L, self.tb) ^ (self._fold(L, self.tb - 1) << 1)) & ((1 << self.tb) - 1))
                  for L in self.H]
            prov = alt = -1
            for k in range(len(self.H) - 1, -1, -1):
                if self.tag[k][idx[k]] == tg[k]:
                    if prov < 0:
                        prov = k
                    elif alt < 0:
                        alt = k
                        break
            bi = pc & 4095
            base_pred = self.base[bi] >= 2
            if prov >= 0:
                pred = self.ctr[prov][idx[prov]] >= 4
                altpred = self.ctr[alt][idx[alt]] >= 4 if alt >= 0 else base_pred
                c = self.ctr[prov][idx[prov]]
                if c in (3, 4) and self.u[prov][idx[prov]] == 0:   # weak, new entry: use alt
                    final = altpred
                else:
                    final = pred
            else:
                pred = altpred = final = base_pred
            if final != t:
                miss[b] = miss.get(b, 0) + 1
            # update
            if prov >= 0:
                c = self.ctr[prov][idx[prov]]
                self.ctr[prov][idx[prov]] = min(7, c + 1) if t else max(0, c - 1)
                if pred != altpred:
                    uu = self.u[prov][idx[prov]]
                    self.u[prov][idx[prov]] = min(3, uu + 1) if pred == t else max(0, uu - 1)
            else:
                c = self.base[bi]
                self.base[bi] = min(3, c + 1) if t else max(0, c - 1)
            if final != t and prov < len(self.H) - 1:
                start = prov + 1
                done = False
                for k in range(start, len(self.H)):
                    if self.u[k][idx[k]] == 0:
                        self.tag[k][idx[k]] = tg[k]
                        self.ctr[k][idx[k]] = 4 if t else 3
                        done = True
                        break
                if not done:
                    for k in range(start, len(self.H)):
                        self.u[k][idx[k]] = max(0, self.u[k][idx[k]] - 1)
            self.tick += 1
            if self.tick % 262144 == 0:
                for k in range(len(self.H)):
                    self.u[k] = bytearray(x >> 1 for x in self.u[k])
            self.ghist = ((self.ghist << 1) | t) & ((1 << 160) - 1)
        return miss


def report(name, s, steps):
    res = {"bimodal": bimodal(s), "gshare16": gshare(s), "TAGE": Tage().run(s)}
    line = f"{name:10s} steps {steps:6d}"
    for k, miss in res.items():
        r = sum(miss.get(b, 0) for b in REMOVED) / steps
        line += f"  {k} {r:.3f}/step"
    print(line, flush=True)
    return {k: sum(miss.get(b, 0) for b in REMOVED) for k, miss in res.items()}


def main():
    print("removed-branch (wx==0, wy==0, aw<bw, aw>bw) mispredicts a step; callgrind: b1 0.762, b51 0.833, b379 0.815")
    tot = {}
    for b in blocks():
        B = load(b)
        s, steps = stream(B)
        r = report(f"{b[0]}-b{b[1]}", s, steps)
        t = tot.setdefault(b[0], dict(steps=0, **{k: 0 for k in r}))
        t["steps"] += steps
        for k, v in r.items():
            t[k] += v
    for g, t in tot.items():
        print(f"{g} pooled: " + "  ".join(f"{k} {t[k] / t['steps']:.3f}/step" for k in ("bimodal", "gshare16", "TAGE")))


if __name__ == "__main__":
    main()
