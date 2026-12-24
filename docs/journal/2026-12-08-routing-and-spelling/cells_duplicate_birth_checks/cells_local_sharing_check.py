"""Price online duplicate tests on unmarked W16 joins; model timing excluded.

Needs NumPy and w16_proxy_overlay_check.py. All <=16-byte semantic operands
are compared by their actual short byte strings. Every longer join compares
using the local policy's OWN child handles and independently misses aliases.
This measures recursive false negatives in the fixed marked induction order.
"""

from argparse import ArgumentParser
from collections import Counter, deque
from pathlib import Path
import numpy as np
from w16_proxy_overlay_check import BandList, rle1, sa_doubling


def birth_log(t):
    n = len(t)
    sa = sa_doubling(t, True)
    p = int(np.nonzero(sa == 0)[0][0])
    last = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    cut = sorted(set([0, p, p + 1, n] + (np.nonzero(last[1:] != last[:-1])[0] + 1).tolist()))
    width = np.diff(cut).tolist()
    labels = last[cut[:-1]].tolist()
    marks = [x == p for x in cut[:-1]]
    size = [1] * len(width)
    current = list(range(len(width)))
    images = BandList(sorted(current, key=labels.__getitem__))
    sources = BandList(current)
    log = []
    while images.last != sources.last:
        a, z = images.last, sources.last
        u, v = current[z], current[a]
        j = len(size)
        size.append(size[u] + size[v])
        marks.append(marks[u] or marks[v])
        if width[a] > width[z]:
            width[a] -= width[z]
            new = z
            sources.remove(z)
            sources.insert_after(z, a)
        elif width[a] < width[z]:
            width[z] -= width[a]
            new = a
            images.remove(a)
            images.insert_after(a, z)
        else:
            new = z
            images.remove(a)
            sources.remove(z)
            sources.replace(a, z)
        nxt = images.next[new]
        twin = current[nxt] if nxt != -1 else -1
        log.append((u, v, twin))
        current[new] = j
    return labels, marks, size, log


def price(path):
    t = rle1(Path(path).read_bytes()[:200000])
    labels, marks, size, log = birth_log(t)
    for policy in ("full", "prev", "succ", "prev+succ", "eight", "eight+succ"):
        cls = [bytes([c]) for c in labels]
        keys = [None] * len(cls)
        cache = {}
        recency = deque(maxlen=8 if "eight" in policy else 1)
        saved = 0
        for u, v, s in log:
            j = len(cls)
            pair = (cls[u], cls[v])
            if size[j] <= 16 and not marks[j]:
                name = cls[u] + cls[v]
            elif marks[j]:
                name = j
            else:
                prev = recency if policy in ("prev", "prev+succ", "eight", "eight+succ") else ()
                candidates = ([s] if "succ" in policy and s != -1 else []) + list(prev)
                hit = (
                    cache.get(pair)
                    if policy == "full"
                    else next(
                        (cls[k] for k in candidates if keys[k] == pair and not marks[k]), None
                    )
                )
                name = j if hit is None else hit
                if hit is not None:
                    saved += 1
                if policy == "full":
                    cache[pair] = name
            cls.append(name)
            keys.append(pair)
            recency.append(j)
        print(path, policy, "saved over-16 births", saved)


if __name__ == "__main__":
    p = ArgumentParser(description=__doc__)
    p.add_argument("paths", nargs="+")
    for x in p.parse_args().paths:
        price(x)
