"""Paired whole calls: pair.py ROUNDS WORKERS CALLS ROUTE FILE ARM_DIR BUILD ARM...
Every round runs each arm once in its own process, the order rotated and reversed in turn. An
arm's round value is the mean of its calls after the first. Ratios are to the first arm: the
geometric mean of the rounds' ratios and its 95% t interval. Every output hash must agree.
"""

import math
import statistics as st
import subprocess
import sys

rounds, w, calls, route, f, d, build, *arms = sys.argv[1:]
T = {8: 2.365, 10: 2.262, 12: 2.201, 16: 2.131, 20: 2.093, 24: 2.069, 32: 2.040, 40: 2.023}
v = {a: [] for a in arms}
rss = {a: [] for a in arms}
seen = set()
for r in range(int(rounds)):
    k = r % len(arms)
    order = arms[k:] + arms[:k]
    if r // len(arms) % 2:
        order.reverse()
    for a in order:
        *ms, peak, x = subprocess.run(
            [f"{d}/{a}-{build}", f, w, calls, route], capture_output=True, text=True, check=True
        ).stdout.split()
        seen.add(x)
        rss[a].append(int(peak))
        v[a].append(st.mean([float(m) for m in ms][1:] or [float(ms[0])]))
assert len(seen) == 1, seen
print(f"{route} {build} {f.split('/')[-1]} workers={w} rounds={rounds} hash={seen.pop()}")
for a in arms:
    q = [math.log(x / y) for x, y in zip(v[a], v[arms[0]])]
    m, e = st.mean(q), T[int(rounds)] * st.stdev(q) / math.sqrt(len(q))
    print(
        f"  {a:10} median {st.median(v[a]):8.2f} ms  {math.exp(m):.4f}"
        f" [{math.exp(m - e):.4f}, {math.exp(m + e):.4f}]  peak {st.median(rss[a]) / 1024:.1f} MiB"
        f" ({st.median(rss[a]) / st.median(rss[arms[0]]):.3f})"
    )
