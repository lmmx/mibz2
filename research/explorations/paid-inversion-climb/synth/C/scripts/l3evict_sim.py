#!/usr/bin/env python3
"""Witness 2 for synth/C/b-seed-sys-output-l3-evict.md: a shared-L3 occupancy model of the direct route, with
and without EvictOutput (CLFLUSHOPT of each finished output line after its tile CRC).

MODEL, not measurement (evidence class UNKNOWN). It asks one question: if ten workers each reuse a scratch set
of W bytes every block, publish a page tape of T bytes per block in a pooled Buffer, read I bytes of compressed
input and write O bytes of never-reread fresh output, how many scratch/tape lines does a 20 MiB 16-way L3 lose
to DRAM per block, under four replacement policies, when the output lines stay until evicted (shipped) or are
invalidated after their tile (EvictOutput)? The measured in-situ induced traffic (witness 1: 1,282 KB read,
1,156 KB written per block) calibrates W per policy; the flush arm is then read at that W.

Scale: every size divided by SCALE (8): 2,560 sets x 16 ways = 2.62 MB stands for 20.97 MB; the access stream
is one L3-visible access per line per block (L2 hits are invisible to the L3, which is what an inclusive L3
sees). Addresses hash to sets uniformly. Output first touch is a zero-fill (slot, no DRAM read: the kernel's
clear_page), dirty. Flush = write back if dirty, then invalidate (an invalid way is the first victim).

Per block per worker (unscaled defaults): O = 900,000 B (x1 mean n); I = 50,880 B (47,419,732 / 932, one
decode pass; the magic scan precedes every plan); T = 2 m + dictionary = 228 KB + 57 KB (m 114,024 a block =
26,567,581 / 233; codes 3,553 a block x 16 B slots); W swept. Workers interleave in 16-line chunks, start at
random phases, and each block does Plan(i) (input, scratch, tape write into a pooled Buffer, LIFO free list)
then Finish(i - 10) (tape read, output write, tile of 32 KiB). Ten blocks warm, ten measured.

Policies: LRU; SRRIP (insert 2), BRRIP (insert 3, 1/32 at 2), DRRIP (set dueling of the two); and the
Skylake-family L3 policy measured by Abel and Reineke (nanoBench, uops.info/cache.html: Skylake, Kaby Lake,
Coffee Lake; Comet Lake is the same core and uncore generation, not itself listed): QLRU_H11_M1_R0_U0 in
dedicated sets (2-bit ages; a hit sets age 1 if it was 2 or 3, else 0; a miss replaces the leftmost age-3 line
and inserts at age 1; after an access, if no line has age 3, all ages rise until one does), and in follower
sets a switch to a variant that "occasionally inserts new blocks with age 3". QLRU is the dedicated policy
everywhere, QLRU-T the variant everywhere with probability 1/16, QLRU-T15 the Haswell-like 15/16 (an extreme),
QLRU-A set dueling between QLRU and QLRU-T (misses in the dedicated sets push followers to the variant).

Usage:  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_sim.py [--quick]
            [--policies LRU,SRRIP,BRRIP,DRRIP,QLRU,QLRU-T,QLRU-T15,QLRU-A] [--W 600000,800000,...] [--tag NAME]
Output: scripts/out/l3evict_sim[-TAG].json and a table (per policy, W: induced KB read/written per block, both
arms).
"""
import json
import os
import random
import sys

SCALE = 8
LINE = 64
WAYS = 16
SETS = 20 * 2 ** 20 // LINE // WAYS // SCALE      # 2,560
O_B, I_B, T_B = 900_000, 50_880, 228_048 + 56_848
TILE_LINES = (32 << 10) // LINE // SCALE        # 64 scaled lines per tile
WORKERS, WARM, MEAS = 10, 10, 10
CHUNK = 16


def h(a):
    # line address -> set: a fixed odd multiplier gives a uniform-looking spread of consecutive lines
    return ((a * 0x9E3779B1) >> 7) % SETS


class Cache:
    """16-way set-associative cache; policies LRU, SRRIP, BRRIP, DRRIP (2-bit RRPV, set dueling)."""

    def __init__(self, policy, seed=1):
        self.policy = policy
        self.tag = [[-1] * WAYS for _ in range(SETS)]
        self.meta = [[0] * WAYS for _ in range(SETS)]     # LRU: last-use tick; RRIP: rrpv
        self.dirty = [[False] * WAYS for _ in range(SETS)]
        self.where = {}                                    # addr -> (set, way)
        self.tick = 0
        self.rng = random.Random(seed)
        self.psel, self.psel_max = 512, 1023
        self.leader = {}
        if policy in ("DRRIP", "QLRU-A"):
            for s in range(0, SETS, SETS // 32):
                self.leader[s] = "S"
                self.leader[s + 1] = "B"
        self.reads = self.writes = 0                       # DRAM line fills / write-backs
        self.by = {}                                       # kind -> [fills, writebacks]

    def _insert_rrpv(self, s):
        p = self.policy
        if p.startswith("QLRU"):
            if p == "QLRU":
                return 1
            if p == "QLRU-T15":
                return 3 if self.rng.random() < 15 / 16 else 1
            if p == "QLRU-A":
                lead = self.leader.get(s)
                variant = lead == "B" or (lead is None and self.psel >= 512)
                if not variant:
                    return 1
            return 3 if self.rng.random() < 1 / 16 else 1
        if p == "DRRIP":
            lead = self.leader.get(s)
            p = "SRRIP" if lead == "S" else "BRRIP" if lead == "B" else ("SRRIP" if self.psel < 512 else "BRRIP")
        if p == "SRRIP":
            return 2
        return 2 if self.rng.random() < 1 / 32 else 3

    def _age(self, s):
        """QLRU U0: while no valid line has age 3, every age rises by one"""
        tags, m = self.tag[s], self.meta[s]
        valid = [w for w in range(WAYS) if tags[w] != -1]
        if not valid:
            return
        top = max(m[w] for w in valid)
        if top < 3:
            d = 3 - top
            for w in valid:
                m[w] = min(3, m[w] + d)

    def _victim(self, s):
        tags = self.tag[s]
        for w in range(WAYS):
            if tags[w] == -1:
                return w
        m = self.meta[s]
        if self.policy == "LRU":
            return min(range(WAYS), key=m.__getitem__)
        while True:
            for w in range(WAYS):
                if m[w] >= 3:
                    return w
            for w in range(WAYS):
                m[w] += 1

    def access(self, a, kind, write, zero_fill=False):
        self.tick += 1
        hit = self.where.get(a)
        q = self.policy.startswith("QLRU")
        if hit is not None:
            s, w = hit
            if self.policy == "LRU":
                self.meta[s][w] = self.tick
            elif q:
                self.meta[s][w] = 1 if self.meta[s][w] >= 2 else 0
                self._age(s)
            else:
                self.meta[s][w] = 0
            if write:
                self.dirty[s][w] = True
            return True
        s = h(a)
        if self.policy in ("DRRIP", "QLRU-A") and s in self.leader:   # a miss in a leader set votes against it
            if self.leader[s] == "S":
                self.psel = min(self.psel_max, self.psel + 1)
            else:
                self.psel = max(0, self.psel - 1)
        w = self._victim(s)
        old = self.tag[s][w]
        if old != -1:
            if self.dirty[s][w]:
                self.writes += 1
                self.by.setdefault(self.kind_of(old), [0, 0])[1] += 1
            del self.where[old]
        self.tag[s][w] = a
        self.where[a] = (s, w)
        self.dirty[s][w] = write
        self.meta[s][w] = self.tick if self.policy == "LRU" else self._insert_rrpv(s)
        if q:
            self._age(s)
        if not zero_fill:
            self.reads += 1
            self.by.setdefault(kind, [0, 0])[0] += 1
        return False

    def flush(self, a):
        hit = self.where.pop(a, None)
        if hit is None:
            return
        s, w = hit
        if self.dirty[s][w]:
            self.writes += 1
            self.by.setdefault("output", [0, 0])[1] += 1
        self.tag[s][w] = -1
        self.dirty[s][w] = False

    kinds = {}

    def kind_of(self, a):
        return Cache.kinds.get(a >> 40, "?")


def run(policy, W_B, evict, seed=1):
    Cache.kinds = {1: "scratch", 2: "tape", 3: "input", 4: "output"}
    c = Cache(policy, seed)
    rng = random.Random(seed + 7)
    wl = max(1, W_B // LINE // SCALE)
    tl = max(1, T_B // LINE // SCALE)
    il = max(1, I_B // LINE // SCALE)
    ol = max(1, O_B // LINE // SCALE)
    scratch = [[(1 << 40) | (k << 28) | j for j in range(wl)] for k in range(WORKERS)]
    pool_free = list(range(WORKERS * 3))
    buf_of = {}
    next_in = [0]
    next_out = [0]

    def plan_ops(blk, k):
        b = pool_free.pop() if pool_free else len(buf_of) + 1000
        buf_of[blk] = b
        ops = []
        for j in range(il):
            ops.append(((3 << 40) | next_in[0], "input", False, False, False))
            next_in[0] += 1
        sc = scratch[k]
        for j in range(wl):
            ops.append((sc[j], "scratch", True, False, False))
        for j in range(tl):
            ops.append(((2 << 40) | (b << 24) | j, "tape", True, False, False))
        return ops

    def finish_ops(blk):
        b = buf_of.pop(blk)
        ops = []
        for j in range(tl):
            ops.append(((2 << 40) | (b << 24) | j, "tape", False, False, False))
        base = next_out[0]
        next_out[0] += ol
        flushed = 0
        for j in range(ol):
            ops.append(((4 << 40) | (base + j), "output", True, True, False))
            if evict and (j + 1) % TILE_LINES == 0:
                # after the tile's CRC: flush every finished line except the newest (the next spelled
                # bytes, or a vector overshoot, may still touch it); it goes with the next tile
                for q in range(flushed, j):
                    ops.append(((4 << 40) | (base + q), "output", False, False, True))
                flushed = j
        if evict:
            for q in range(flushed, ol):
                ops.append(((4 << 40) | (base + q), "output", False, False, True))
        ops.append((b, "free", False, False, "free"))
        ops.append((0, "fin", False, False, "fin"))
        return ops

    # each worker: a queue of ops for its blocks; blocks numbered globally k + 10 s
    total = WARM + MEAS
    queues = []
    for k in range(WORKERS):
        q = []
        for s_ in range(total):
            q.append(("plan", s_ * WORKERS + k, k))
            if s_ >= 1:
                q.append(("finish", (s_ - 1) * WORKERS + k, k))
        queues.append(q)
    cur = [[] for _ in range(WORKERS)]
    qi = [0] * WORKERS
    started = [rng.randrange(0, 4000) for _ in range(WORKERS)]   # desynchronise the workers
    snap = None
    measure_from = WARM * WORKERS
    done_plans = 0
    fin_after = [0]
    t = 0
    active = set(range(WORKERS))
    while active:
        t += 1
        for k in list(active):
            if started[k] > 0:
                started[k] -= CHUNK
                continue
            n = CHUNK
            while n > 0:
                if not cur[k]:
                    if qi[k] >= len(queues[k]):
                        active.discard(k)
                        break
                    kind, blk, kk = queues[k][qi[k]]
                    qi[k] += 1
                    if kind == "plan":
                        cur[k] = plan_ops(blk, kk)
                        done_plans += 1
                        if done_plans == measure_from and snap is None:
                            snap = (c.reads, c.writes, {x: list(v) for x, v in c.by.items()})
                    else:
                        cur[k] = finish_ops(blk)
                    cur[k].reverse()
                op = cur[k].pop()
                a, kind_, write, zero, fl = op
                if fl == "free":
                    pool_free.append(a)
                    continue
                if fl == "fin":
                    if snap is not None:
                        fin_after[0] += 1
                    continue
                if fl:
                    c.flush(a)
                else:
                    c.access(a, kind_, write, zero_fill=zero)
                n -= 1
    r0, w0, by0 = snap
    plans_after = total * WORKERS - measure_from
    blocks = (plans_after + fin_after[0]) / 2   # block-equivalents in the measured interval
    per = SCALE * LINE / 1e3 / blocks       # scaled lines -> KB per block
    kinds = {}
    for x, v in c.by.items():
        v0 = by0.get(x, [0, 0])
        kinds[x] = [round((v[0] - v0[0]) * per, 1), round((v[1] - v0[1]) * per, 1)]
    out_w = kinds.get("output", [0, 0])[1]
    return dict(policy=policy, W_KB=W_B / 1e3, evict=evict,
                read_KB_block=round((c.reads - r0) * per, 1), write_KB_block=round((c.writes - w0) * per, 1),
                induced_read_KB_block=round((c.reads - r0) * per - kinds.get("input", [0, 0])[0], 1),
                induced_write_KB_block=round((c.writes - w0) * per - out_w, 1),
                by_kind_KB_block=kinds)


def arg(name, default):
    if name in sys.argv:
        return sys.argv[sys.argv.index(name) + 1]
    return default


def main():
    quick = "--quick" in sys.argv
    Ws = [600_000, 800_000, 1_000_000, 1_200_000, 1_400_000, 1_600_000, 2_000_000, 2_400_000] if not quick \
        else [1_000_000]
    pols = ["LRU", "SRRIP", "BRRIP", "DRRIP"] if not quick else ["LRU", "DRRIP"]
    pols = arg("--policies", ",".join(pols)).split(",")
    Ws = [int(x) for x in arg("--W", ",".join(map(str, Ws))).split(",")]
    tag = arg("--tag", "")
    res = []
    for p in pols:
        for W in Ws:
            a = run(p, W, False)
            b = run(p, W, True)
            res.append(dict(policy=p, W_KB=W / 1e3, shipped=a, evict=b))
            print(f"{p:6s} W {W/1e3:6.0f} KB | shipped induced R {a['induced_read_KB_block']:7.1f} "
                  f"W {a['induced_write_KB_block']:7.1f} KB/block | evict induced R {b['induced_read_KB_block']:7.1f} "
                  f"W {b['induced_write_KB_block']:7.1f} | out wb {a['by_kind_KB_block'].get('output',[0,0])[1]:6.1f}"
                  f" / {b['by_kind_KB_block'].get('output',[0,0])[1]:6.1f}", flush=True)
    os.makedirs(os.path.join(os.path.dirname(__file__), "out"), exist_ok=True)
    name = "l3evict_sim" + (f"-{tag}" if tag else "") + ".json"
    with open(os.path.join(os.path.dirname(__file__), "out", name), "w") as f:
        json.dump(dict(scale=SCALE, sets=SETS, ways=WAYS, O_B=O_B, I_B=I_B, T_B=T_B, tile_lines=TILE_LINES,
                       workers=WORKERS, warm=WARM, meas=MEAS, results=res), f, indent=1)


if __name__ == "__main__":
    main()
