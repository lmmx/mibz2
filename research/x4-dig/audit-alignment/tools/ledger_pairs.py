#!/usr/bin/env python3
"""Paired per-cycle ratios from run_ledger.sh output: E/D (THP, default), K/J (THP, JCC-32B),
J/D (JCC-32B vs default). Per process: median of rounds 1..2 of in-API core-ms (user+sys) and api_ms."""
import re, sys, statistics as st, random, collections
cur = {}; cyc = None; arm = None
data = collections.defaultdict(dict)
for line in open(sys.argv[1]):
    m = re.match(r"== cycle (\d+) arm (\w)", line)
    if m: cyc, arm = int(m.group(1)), m.group(2); data[cyc][arm] = []; continue
    m = re.match(r"round (\d+) (.*)", line)
    if m and int(m.group(1)) > 0:
        kv = m.group(2).split(); d = {kv[i]: float(kv[i+1]) for i in range(0, len(kv), 2)}
        data[cyc][arm].append(d)
def val(c, a, k):
    rs = data[c][a]
    return st.median((r["user_ms"] + r["sys_ms"]) if k == "core" else r[k] for r in rs)
def ci(v):
    rnd = random.Random(7); bs = sorted(st.median(rnd.choices(v, k=len(v))) for _ in range(4000)); return bs[100], bs[3899]
for num, den, name in [("E", "D", "THP/plain default"), ("K", "J", "THP/plain JCC-32B"), ("J", "D", "JCC-32B/default plain"), ("K", "E", "JCC-32B/default THP")]:
    for k in ("core", "api_ms", "sys_ms", "user_ms"):
        v = [val(c, num, k) / val(c, den, k) for c in sorted(data) if num in data[c] and den in data[c]]
        lo, hi = ci(v)
        print(f"{name:24} {k:8} median {st.median(v):.4f} (95% {lo:.3f}, {hi:.3f}) wins {sum(x < 1 for x in v)}/{len(v)}")
