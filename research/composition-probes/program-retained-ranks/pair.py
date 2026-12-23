"""Paired whole calls: pair.py ROUNDS WORKERS CALLS FILE ARM_DIR BUILD ARM...
Every round runs each arm once in its own process, the order rotated and reversed in turn. An
arm's round value is the mean of its calls after the first. Ratios are to the first arm: the
geometric mean of the rounds' ratios and its 95% t interval. Every output hash must agree.
"""

import math, statistics as st, subprocess, sys

rounds, w, calls, f, d, build, *arms = sys.argv[1:]
T = {8: 2.365, 10: 2.262, 12: 2.201, 16: 2.131, 20: 2.093, 24: 2.069, 30: 2.045, 40: 2.023}
v = {a: [] for a in arms}
first = {a: [] for a in arms}
h = set()
for r in range(int(rounds)):
    k = r % len(arms)
    o = arms[k:] + arms[:k]
    if r // len(arms) % 2:
        o.reverse()
    for a in o:
        *ms, x = subprocess.run(
            [f"{d}/{a}-{build}", f, w, calls], capture_output=True, text=True, check=True
        ).stdout.split()
        ms = [float(m) for m in ms]
        h.add(x)
        first[a].append(ms[0])
        v[a].append(st.mean(ms[1:] or ms))
assert len(h) == 1, h
print(f"{build} {f.split('/')[-1]} workers={w} rounds={rounds} hash={h.pop()}")
for a in arms:
    out = [f"  {a:16} median {st.median(v[a]):8.2f} ms"]
    for name, t in (("later", v), ("first", first)):
        q = [math.log(x / y) for x, y in zip(t[a], t[arms[0]])]
        m, e = st.mean(q), T[int(rounds)] * st.stdev(q) / math.sqrt(len(q))
        out.append(f"{name} {math.exp(m):.4f} [{math.exp(m - e):.4f}, {math.exp(m + e):.4f}]")
    print("  ".join(out))
