#!/usr/bin/env python3
"""jlr_cache.py: locality check of candidate join-log-replay-V4 (C / b-seed-dyn-rope-elim-fused-sealwire, candidate 2).
Build-free: Python 3 + numpy on the shared captures; nothing compiled.

V4 moves the tape stream (141 KB a block written, plus the join source reads) out of the elimination loop and puts an
8 B-a-step log stream (57 KB a block) in its place, then replays the log before assign_bottom and the seal. Neither
the inventor nor the map prices what that does to the caches. This script replays, per capture block, the exact
access stream of both bodies (from jlr_check.eliminate's trace: every node line the step touches, every tape window
of every join, every log slot, and the replay) through a two-level LRU model of one i9 core (L1d 32 KiB 8-way,
L2 256 KiB 4-way, 64 B lines, random 4 KiB page colouring), with

  phase 0  node build: every arena node written once (the arena is hot when elimination starts; tape and log cold
           except the 256 B identity table);
  phase 1  the elimination loop (shipped: nodes + join tape windows; V4: nodes + one log slot a step);
  phase 2  V4 only: the replay (log slot read + the join tape windows, in creation order);
  phase 3  assign_bottom's two-ended side-1 walk and the seal's side-0 walk over the surviving nodes, reading each
           surviving word's first 32 tape bytes.

Classes counted: CHAIN1 = phase-1 loads of the node that becomes the next x or y (the dependent chain); LINK1 = the
other phase-1 node accesses (link rewrites, off the chain); CHAIN3 = phase-3 node accesses (list walks: dependent);
streams (tape, log). Prices (vocab/prices.md, atlas ns at 10 threads): an L2 miss on a dependent hop costs
rand_hop_l3_1m - rand_hop_l2_128k = 17.36 ns fully exposed, or rand_hop_mlp_open_l3 - rand_hop_mlp_open_l2 = 3.12 ns
at Open's measured MLP; an L1 miss that hits L2 costs 3.91 - 1.024 = 2.89 ns exposed or 1.33 - 0.67 = 0.66 ns.
This is a MODEL (no prefetcher, no other data of the block in the caches, LRU instead of the i9's replacement):
its deltas are screening numbers, labelled PRICED-model, never measurements.

    python3 jlr_cache.py      # 16 captures, about 1-2 minutes; writes out/jlr_cache.json
"""
import json
import random
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import jlr_check as J  # noqa: E402

X1 = dict(steps=2_668_970, puts=1_647_746)
PR = dict(l2miss_dep=21.27 - 3.91, l2miss_mlp=4.45 - 1.33, l1miss_dep=3.91 - 1.024, l1miss_mlp=1.33 - 0.67)


class LRU:
    def __init__(self, size, ways):
        self.nsets = size // (ways * 64)
        self.ways = ways
        self.sets = [[] for _ in range(self.nsets)]

    def access(self, ln):
        s = self.sets[ln % self.nsets]
        if ln in s:
            if s[-1] != ln:
                s.remove(ln)
                s.append(ln)
            return True
        s.append(ln)
        if len(s) > self.ways:
            s.pop(0)
        return False


class Core:
    def __init__(self, seed):
        self.l1 = LRU(32 * 1024, 8)
        self.l2 = LRU(256 * 1024, 4)
        self.pages = {}
        self.rng = random.Random(seed)
        self.st = Counter()

    def phys(self, region, ln):
        pg = (region, ln >> 6)
        f = self.pages.get(pg)
        if f is None:
            f = self.rng.randrange(1 << 20)
            self.pages[pg] = f
        return (f << 6) | (ln & 63)

    def touch(self, region, ln, cls):
        p = self.phys(region, ln)
        if self.l1.access(p):
            self.st[cls + ".l1"] += 1
            return
        if self.l2.access(p):
            self.st[cls + ".l2"] += 1
            return
        self.st[cls + ".miss"] += 1

    def node(self, i, cls):
        self.touch("arena", i >> 2, cls)

    def tape(self, off, ln, cls):
        for q in range(off >> 6, ((off + max(ln, 1) - 1) >> 6) + 1):
            self.touch("tape", q, cls)

    def log(self, k, cls):
        self.touch("log", k >> 3, cls)


def phase1(core, trace, mode):
    for ev in trace:
        if ev[0] == "J":
            for kind, a, ln in ev[1]:
                core.tape(a, ln, "tape1")
        elif ev[0] == "G":
            core.log(ev[1], "log1")
        elif ev[0] == "K":
            kind = ev[1]
            if kind == "self":
                _, _, x, px, py = ev
                core.node(x, "link1")
                core.node(px, "chain1")
                core.node(py, "chain1")
            elif kind == "lt":
                _, _, x, px, y, ny = ev
                core.node(x, "link1")
                core.node(y, "link1")
                core.node(ny, "link1")
                core.node(px, "chain1" if ny != 0 else "link1")
            elif kind == "gt":
                _, _, y, py, x, nx = ev
                core.node(y, "link1")
                core.node(x, "link1")
                core.node(nx, "link1")
                core.node(py, "chain1" if nx != 0 else "link1")
            else:
                _, _, x, px, y, py0, ny0, py1 = ev
                core.node(x, "link1")
                core.node(y, "link1")
                core.node(py0, "link1")
                core.node(ny0, "link1")
                core.node(px, "chain1" if ny0 != 0 else "link1")
                core.node(py1, "chain1")


def phase2(core, trace):
    k = 0
    for ev in trace:
        if ev[0] == "R":
            core.log(k, "log2")
            k += 1
            for kind, a, ln in ev[1]:
                core.tape(a, ln, "tape2")


def phase3(core, res):
    prev, nxt, word = res["prev"], res["nxt"], res["word"]
    first, last = nxt[1][0], prev[1][0]
    core.node(0, "chain3")
    while first != last and first != 0:
        core.node(first, "chain3")
        core.node(last, "chain3")
        nf, pl = nxt[1][first], prev[1][last]
        if nf == last:
            break
        first, last = nf, pl
    i = nxt[0][0]
    guard = 0
    while i != 0 and guard < 1 << 20:
        core.node(i, "chain3")
        w = word[i]
        if w:
            p, ln = w & J.FLAT_MASK, w >> 19
            core.tape(p, min(ln, 32) if ln < J.FLAT_ESC else 32, "tape3")
        i = nxt[0][i]
        guard += 1


def run(B, name, seed=1):
    A, ns, widest = J.arena_from_strips([tuple(int(t) for t in r) for r in B.strips], B.n)
    nodes = len(A[4])
    out = {}
    for mode in ("bm8", "v4"):
        v, limit = J.fresh_tape(J.FLAT_SPACE + 64, seed)
        tr = []
        res = J.eliminate(A, B.n, v, limit, 256, mode, rec=False, trace=tr)
        core = Core(seed * 7919 + 13)
        for i in range(nodes):                       # phase 0: node build writes the arena
            core.node(i, "build")
        core.tape(0, 256, "build")                   # identity table of FlatSlice::create
        phase1(core, tr, mode)
        if mode == "v4":
            phase2(core, tr)
        phase3(core, res)
        out[mode] = dict(core.st)
        out[mode]["steps"] = res["taken"]
        out[mode]["joins"] = len(res["joins"])
    return out


def main():
    allr = {}
    for b in J.blocks():
        name = f"{b[0]}-b{b[1]}"
        B = J.load(b)
        r = run(B, name)
        allr[name] = r
        s, v = r["bm8"], r["v4"]
        print(f"{name}: chain1 miss {s.get('chain1.miss', 0)}->{v.get('chain1.miss', 0)} "
              f"l2hit {s.get('chain1.l2', 0)}->{v.get('chain1.l2', 0)} | link1 miss {s.get('link1.miss', 0)}->"
              f"{v.get('link1.miss', 0)} | chain3 miss {s.get('chain3.miss', 0)}->{v.get('chain3.miss', 0)} "
              f"l2hit {s.get('chain3.l2', 0)}->{v.get('chain3.l2', 0)} | tape3 miss {s.get('tape3.miss', 0)}->"
              f"{v.get('tape3.miss', 0)}", flush=True)
    pooled = {}
    for tag in ("x1", "dev"):
        agg = {"bm8": Counter(), "v4": Counter()}
        for name, r in allr.items():
            if name.startswith(tag):
                for mode in agg:
                    agg[mode].update(r[mode])
        steps = agg["bm8"]["steps"]
        scale = X1["steps"] / steps if tag == "x1" else 233 / 8
        d = {}
        for cls in ("chain1", "link1", "chain3", "tape3"):
            for lev in ("l1", "l2", "miss"):
                d[f"{cls}.{lev}"] = (agg["bm8"].get(f"{cls}.{lev}", 0), agg["v4"].get(f"{cls}.{lev}", 0))

        def ms(n, price):
            return n * scale * price / 1e6
        dm1 = d["chain1.miss"][0] - d["chain1.miss"][1]
        dl1 = d["chain1.l2"][0] - d["chain1.l2"][1] + dm1          # L1 misses removed (incl. those that were L2 misses)
        dm3 = d["chain3.miss"][1] - d["chain3.miss"][0]
        dl3 = d["chain3.l2"][1] - d["chain3.l2"][0] + dm3
        price = dict(
            loop_gain_exposed=ms(dm1, PR["l2miss_dep"]) + ms(dl1 - dm1, PR["l1miss_dep"]),
            loop_gain_mlp=ms(dm1, PR["l2miss_mlp"]) + ms(dl1 - dm1, PR["l1miss_mlp"]),
            seal_loss_exposed=ms(dm3, PR["l2miss_dep"]) + ms(dl3 - dm3, PR["l1miss_dep"]),
            seal_loss_mlp=ms(dm3, PR["l2miss_mlp"]) + ms(dl3 - dm3, PR["l1miss_mlp"]),
        )
        pooled[tag] = dict(counts=d, steps=steps, scale=scale, ms=price,
                           totals={m: dict(agg[m]) for m in agg})
        print(f"[{tag}] steps {steps} (scale {scale:.2f}) counts shipped->v4: "
              + ", ".join(f"{k} {a}->{b}" for k, (a, b) in d.items()))
        print(f"   loop chain: L2 misses removed {dm1} ({dm1 / steps:.4f}/step), L1 misses removed {dl1} "
              f"({dl1 / steps:.4f}/step) -> gain {price['loop_gain_mlp']:.2f} (MLP) .. {price['loop_gain_exposed']:.2f} "
              f"(exposed) ms x1-equivalent")
        print(f"   seal walks: L2 misses added {dm3}, L1 misses added {dl3} -> loss {price['seal_loss_mlp']:.2f} (MLP) .. "
              f"{price['seal_loss_exposed']:.2f} (exposed) ms")
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out/jlr_cache.json").write_text(json.dumps(dict(blocks=allr, pooled=pooled), indent=1) + "\n")


if __name__ == "__main__":
    main()
