#!/usr/bin/env python3
"""The order of the pool's work with blocks claimed two at a time, by a simulation of `Pool::take` and `Claims::claim`.

usage: order.py BLOCKS [COPIES] [WORKERS] [--window BLOCKS_A_WORKER] [--jitter SHARE] [--fulls 0] [H F C E h f o]
       order.py --check           made files with blocks for the shipped reader between those for the lanes: no slower than shipped

BLOCKS is a list `index level bit symbols literals rows ...` as `../../shipped` writes it, or made:KINDS*TIMES, a letter a block: F full and for the
lanes; W as long, with all 256 byte values, so for the shipped reader; t tiny; r tiny in bits, with as many rows as a full one.
The costs are model prices in thousands of cycles for a mean block (`../../prices/J-result.md`): H, F, C, E the shipped Huffman stage, front, constructor
to walk, and finish; h, o, f the joined Huffman stage with two lanes and with one, and the joined front.
They grow with a block's symbols. Nothing is timed and nothing else is in it: not memory, not the cores' share of it, not the
operating system. What it answers is whether workers wait for each other where they did not before.
"""
import heapq
import random
import sys
from collections import namedtuple

FULL = 1 << 16
# what a tiny block may hold a worker while it waits and does not count, and what one holds, in kB (`claim.rs`)
FREE, HOLDS = 512, {"t": 20, "r": 3000}
Block = namedtuple("Block", "bits weight kind")


def run(blocks, workers, window, pairs, cost, jitter, fulls=False, over=False):
    """The end of the last finish, the time that workers waited before there was nothing left to claim, the most buffers out at once, those
    of large blocks alone and all, and the longest claim. `fulls`: a tiny block behind a full one does not count for the window (`Claims::ahead`).
    `over`: a claim passes over whatever lies between two full blocks, as it did at first"""
    rng = random.Random(3)
    n = len(blocks)
    done, front, next_ = [False] * n, 0, 0
    full = [b.kind == "F" for b in blocks]
    small = [fulls and i > 0 and blocks[i].bits < FULL and full[i - 1] for i in range(n)]
    left, before = [0] * (n + 1), [0] * (n + 1)
    for i in range(n):
        before[i + 1] = before[i] + (not small[i])
    for i in reversed(range(n)):
        left[i] = left[i + 1] + full[i]
    ahead = lambda i: before[i] - before[front] if held <= FREE * workers else i - front
    out = []  # (when, one more or one fewer, whether large)
    clock = [(0.0, w) for w in range(workers)]
    heapq.heapify(clock)
    published, idle, waited, end, held, longest = [], [], 0.0, 0.0, 0, 0
    slow = lambda: 1 + jitter * rng.random()
    now = 0.0
    while clock or published:
        # the next thing that happens: a worker asks, or a block is published
        if published and (not clock or published[0][0] <= clock[0][0]):
            now, i = heapq.heappop(published)
            done[i] = True
            held += HOLDS.get(blocks[i].kind, 0) * small[i]
            if i == front:
                for t, w in idle:
                    if next_ < n:
                        waited += now - t
                    heapq.heappush(clock, (now, w))
                idle = []
            continue
        now, w = heapq.heappop(clock)
        if front == n:
            continue
        if done[front]:
            i = front
            held -= HOLDS.get(blocks[i].kind, 0) * small[i]
            front += 1
            t = now + cost["finish"](blocks[i]) * slow()
            out.append((t, -1, blocks[i].kind != "t"))
            end = max(end, t)
            heapq.heappush(clock, (t, w))
            for t0, v in idle:
                if next_ < n:
                    waited += now - t0
                heapq.heappush(clock, (now, v))
            idle = []
            continue
        if next_ < n and ahead(next_) < window:
            first = last = next_
            if pairs and full[first] and left[first] >= 2 and (workers == 1 or left[first] > 2 * workers):
                for i in range(first + 1, n):
                    if ahead(i) >= window or not (over or full[i] or small[i]):
                        break
                    if full[i]:
                        last = i
                        break
            next_ = last + 1
            longest = max(longest, last - first + 1)
            t = now
            if full[first]:
                t += (cost["pair"] if last > first else cost["one"])([blocks[first]] + [blocks[last]] * (last > first)) * slow()
            for i in range(first, last + 1):
                out.append((now if i == first else t, 1, blocks[i].kind != "t"))
                t += cost["rest" if full[i] else "shipped"](blocks[i]) * slow()
                heapq.heappush(published, (t, i))
            heapq.heappush(clock, (t, w))
            continue
        idle.append((now, w))
    out.sort()
    now_, most = [0, 0], [0, 0]
    for _, d, large in out:
        now_ = [now_[0] + d * large, now_[1] + d]
        most = [max(a, b) for a, b in zip(now_, most)]
    return end, waited, most, longest


def made(what):
    kinds, times = what[5:].split("*")
    return [Block(400 if k in "tr" else 2_000_000, 1, k) for k in kinds * int(times)]


def ways(blocks, workers, window, costs, jitter=0.0, fulls=True, over=False):
    """Shipped, joined one block at a time, joined in pairs, as `run` says of each"""
    H, F, C, E, h, f, o = costs
    large = [b.weight for b in blocks if b.kind == "F"]
    mean = sum(large) / len(large)
    of = lambda x: (lambda b: 20 if b.kind == "t" else x * b.weight / mean)
    many = lambda x: (lambda bs: sum(x * b.weight / mean for b in bs))
    # (what no lane reads goes the shipped way whole; of a tiny block with many rows that is nearly true)
    cost = lambda huff, front: {"pair": many(huff), "one": many(huff if huff == H else o), "rest": of(front + C), "shipped": of(H + F + C), "finish": of(E)}
    return [(name, run(blocks, workers, window, two, cost(huff, front), jitter, fulls and two, over), (huff + front + C + E) * len(large) / workers)
            for name, two, huff, front in (("shipped", False, H, F), ("joined costs, one at a time", False, h, f), ("joined, pairs", True, h, f))]


COSTS = (707, 801, 1738, 825, 320, 444, 476)


def check():
    bad = 0
    for what in ("F" + "W" * 6, "F" + "W" * 14, "F" + "W" * 30, "FF" + "W" * 14, "F" + "r" * 14, "F" + "r" * 30, "Fr", "Frr", "Ft", "Ftt", "FFWtr"):
        blocks = made(f"made:{what}*{1200 // len(what)}")
        for workers in (2, 4, 6, 8, 10):
            (_, a, _), _, (_, b, _) = ways(blocks, workers, 4 * workers, COSTS)
            (_, c, _) = ways(blocks, workers, 4 * workers, COSTS, over=True)[2]
            ok = b[0] <= 1.01 * a[0] and b[3] <= 4
            bad += not ok
            if not ok or workers == 10:
                print(f"{what:32} {workers:3} workers: {b[0] / a[0]:.3f} of shipped, claims of {b[3]} at most; passing over anything {c[0] / a[0]:.3f}, {c[3]}{'' if ok else '   NOT AS WANTED'}")
    sys.exit(bool(bad))


def main():
    a, opt = [], {"--window": 4, "--jitter": 0.0, "--fulls": 1}
    it = iter(sys.argv[1:])
    for x in it:
        if x == "--check":
            check()
        elif x in opt:
            opt[x] = float(next(it))
        else:
            a.append(x)
    copies, workers = int(a[1]) if len(a) > 1 else 1, int(a[2]) if len(a) > 2 else 10
    costs = (*map(float, a[3:]), *COSTS[len(a[3:]):])
    if a[0].startswith("made:"):
        blocks = made(a[0]) * copies
    else:
        rows = [list(map(int, l.split())) for l in open(a[0]) if l.strip()]
        spans = [y[2] - x[2] for x, y in zip(rows, rows[1:])] + [2_000_000]
        blocks = [Block(s, r[3], "F" if s >= FULL else "t") for s, r in zip(spans, rows)] * copies
    window = int(opt["--window"] * workers)
    print(f"{sum(b.kind == 'F' for b in blocks)} full blocks of {len(blocks)}, {workers} workers, window {window}")
    base = None
    for name, (end, waited, most, longest), floor in ways(blocks, workers, window, costs, opt["--jitter"], bool(opt["--fulls"])):
        base = base or end
        print(f"  {name:30} {end:12,.0f} k, {end - floor:8,.0f} over equal shares; saved {base - end:8,.0f}; waiting while there was work {waited:8,.0f}; "
              f"buffers out {most[0]} large, {most[1]} in all; longest claim {longest}")


main()
