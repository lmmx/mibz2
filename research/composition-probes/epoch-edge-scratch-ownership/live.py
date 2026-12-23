#!/usr/bin/env python3
"""`live.py EXE FILE...`: retained program bytes on the direct route. Traces one call at 4 workers, then
replays its per-block plan and emit times under the pool's own `take` rule at W workers and a window."""

import heapq
import os
import statistics as st
import subprocess
import sys


def trace(exe, f):
    out = subprocess.check_output([exe, "base", "4", f], text=True, env=os.environ | {"LOG": "1"})
    plan, emit = {}, []
    for line in out.splitlines():
        if line.startswith("L "):
            i, k, a, b, used, cap, n = map(int, line.split()[1:])
            if k == 0:
                plan[i] = (b - a, used, n)
            else:
                emit.append((b - a, n))
    # emission time is a function of the block's length: a line through its rows
    x, y = [n for _, n in emit], [t for t, _ in emit]
    s, c = st.linear_regression(x, y)
    return [(plan[i][0], max(1, c + s * plan[i][2]), plan[i][1], plan[i][2]) for i in sorted(plan)]


def replay(bl, w, window):
    """take(): the front if it is planned, else the next plan inside the window, else wait."""
    n, front, nxt, t = len(bl), 0, 0, 0.0
    ready, free, busy = set(), w, []
    level = blocks = area = barea = peak = idle = 0.0
    while front < n or busy:
        while free:
            if front < n and front in ready:
                heapq.heappush(busy, (t + bl[front][1], 1, front))
                front += 1
            elif nxt < n and nxt - front < window:
                heapq.heappush(busy, (t + bl[nxt][0], 0, nxt))
                nxt += 1
            else:
                break
            free -= 1
        e, kind, i = heapq.heappop(busy)
        area += level * (e - t)
        barea += blocks * (e - t)
        idle += free * (e - t)
        t, free = e, free + 1
        if kind == 0:
            ready.add(i)
            level += bl[i][2]
            blocks += bl[i][2] > 0
            peak = max(peak, level)
        else:
            level -= bl[i][2]
            blocks -= bl[i][2] > 0
    return t, area / t, barea / t, peak, idle / (w * t)


exe = sys.argv[1]
for f in sys.argv[2:]:
    bl = trace(exe, f)
    full = [b for b in bl if b[2]]
    print(f"{f.rsplit('/')[-1]}: {len(bl)} blocks, {len(full)} programs, dictionary bytes median "
          f"{st.median(b[2] for b in full) / 1024:.0f} KiB, plan {st.median(b[0] for b in full) / 1e3:.0f} us, "
          f"emit {st.median(b[1] for b in full) / 1e3:.0f} us; work {sum(b[0] + b[1] for b in bl) / 1e6:.0f} ms")
    for w in (4, 10):
        base = None
        for window in (4 * w, 2 * w, w + w // 2, w):
            t, avg, blocks, peak, idle = replay(bl, w, window)
            base = base or t
            print(f"  W {w:2} window {window:2}: span {t / 1e6:7.2f} ms ({t / base:.4f}) idle {idle:.4f}; retained "
                  f"programs mean {blocks:.2f}, dictionaries mean {avg / 2**20:.2f} peak {peak / 2**20:.2f} MiB")
