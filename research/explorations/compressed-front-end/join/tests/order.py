#!/usr/bin/env python3
"""The order of the pool's work with blocks claimed two at a time, by a simulation of `Pool::take` and `Claims::claim`.

usage: order.py BLOCKS [COPIES] [WORKERS] [--window BLOCKS_A_WORKER] [--jitter SHARE] [--fulls 0] [H F C E h f]

BLOCKS is a list `index level bit symbols literals rows ...` as `../../shipped` writes it. The costs are model prices in thousands of cycles for a
mean block: H, F, C, E the shipped Huffman stage, front, constructor with its chase, and finish; h, f the joined Huffman stage and front.
They grow with a block's symbols. Nothing is timed and nothing else is in it: not memory, not the cores' share of it, not the
operating system. What it answers is whether workers wait for each other where they did not before.
"""
import heapq
import random
import sys

FULL = 1 << 16


def run(blocks, workers, window, claim, cost, jitter, fulls=False):
    """The end of the last finish, the time that workers waited before there was nothing left to claim, and the most buffers out at once, those
    of full blocks alone and all. `fulls`: a tiny block behind a full one does not count for the window (`Claims::ahead`)"""
    rng = random.Random(3)
    n = len(blocks)
    done, front, next_ = [False] * n, 0, 0
    left = [0] * (n + 1)
    free = [fulls and i > 0 and blocks[i][0] < FULL <= blocks[i - 1][0] for i in range(n)]
    before = [0] * (n + 1)
    for i in range(n):
        before[i + 1] = before[i] + (not free[i])
    for i in reversed(range(n)):
        left[i] = left[i + 1] + (blocks[i][0] >= FULL)
    out = []  # (when, one more or one fewer, whether full)
    clock = [(0.0, w) for w in range(workers)]
    heapq.heapify(clock)
    published, idle, waited, end = [], [], 0.0, 0.0
    slow = lambda: 1 + jitter * rng.random()
    now = 0.0
    while clock or published:
        # the next thing that happens: a worker asks, or a block is published
        if published and (not clock or published[0][0] <= clock[0][0]):
            now, i = heapq.heappop(published)
            done[i] = True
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
            front += 1
            t = now + cost["finish"](blocks[i]) * slow()
            out.append((t, -1, blocks[i][0] >= FULL))
            end = max(end, t)
            heapq.heappush(clock, (t, w))
            for t0, v in idle:
                if next_ < n:
                    waited += now - t0
                heapq.heappush(clock, (now, v))
            idle = []
            continue
        if next_ < n and before[next_] - before[front] < window:
            first = last = next_
            full = blocks[first][0] >= FULL
            if claim == 2 and full and left[first] >= 2 and (workers == 1 or left[first] > 2 * workers):
                last = next((i for i in range(first + 1, n) if blocks[i][0] >= FULL), first)
                if before[last] - before[front] >= window:
                    last = first
            next_ = last + 1
            t = now
            if full:
                t += (cost["pair"] if last > first else cost["one"])([blocks[first]] + [blocks[last]] * (last > first)) * slow()
            for i in range(first, last + 1):
                out.append((now if i == first else t, 1, blocks[i][0] >= FULL))
                t += cost["rest"](blocks[i]) * slow() if blocks[i][0] >= FULL else 20
                heapq.heappush(published, (t, i))
            heapq.heappush(clock, (t, w))
            continue
        idle.append((now, w))
    out.sort()
    held = [0, 0]
    most = [0, 0]
    for _, d, full in out:
        held = [held[0] + d * full, held[1] + d]
        most = [max(a, b) for a, b in zip(held, most)]
    return end, waited, most


def main():
    a, opt = [], {"--window": 4, "--jitter": 0.0, "--fulls": 1}
    it = iter(sys.argv[1:])
    for x in it:
        if x in opt:
            opt[x] = float(next(it))
        else:
            a.append(x)
    rows = [list(map(int, l.split())) for l in open(a[0]) if l.strip()]
    copies, workers = int(a[1]) if len(a) > 1 else 1, int(a[2]) if len(a) > 2 else 10
    H, F, C, E, h, f = map(float, a[3:9]) if len(a) > 3 else (699, 795, 1650, 230, 314, 442)
    sizes = [r[2] for r in rows]
    spans = [y - x for x, y in zip(sizes, sizes[1:])] + [2_000_000]
    blocks = [(s, r[3]) for s, r in zip(spans, rows)] * copies
    full = [b[1] for b in blocks if b[0] >= FULL]
    mean = sum(full) / len(full)
    of = lambda x: (lambda b: x * b[1] / mean)
    many = lambda x: (lambda bs: sum(x * b[1] / mean for b in bs))
    window = int(opt["--window"] * workers)
    print(f"{len(full)} full blocks of {len(blocks)}, {workers} workers, window {window}")
    base = None
    for name, claim, huff, front, one in (("shipped", 1, H, F, H), ("joined costs, one at a time", 1, h, f, h), ("joined, pairs", 2, h, f, h * 1.25)):
        cost = {"pair": many(huff), "one": many(one), "rest": of(front + C), "finish": of(E)}
        # (the floor: all the work in equal shares)
        end, waited, most = run(blocks, workers, window, claim, cost, opt["--jitter"], bool(opt["--fulls"]) and claim == 2)
        floor = sum(huff + front + C + E for _ in full) / workers
        base = base or end
        print(f"  {name:30} {end:12,.0f} k, {end - floor:8,.0f} over equal shares; saved {base - end:8,.0f}; waiting while there was work {waited:8,.0f}; buffers out {most[0]} full, {most[1]} in all")


main()
