"""Score a run.sh output: per-arm medians of rounds 1..2 of each process (round 0 is warm-up).

usage: python3 -B score.py RESULTS.txt
"""
import re
import statistics as st
import sys
from collections import defaultdict

rows = defaultdict(list)  # arm -> list of dicts (one per round)
arm = None
cur = None
for line in open(sys.argv[1]):
    m = re.match(r"== cycle (\d+) arm (\w)", line)
    if m:
        arm = m.group(2)
        continue
    m = re.match(r"round (\d+) (.*)", line)
    if m:
        kv = m.group(2).split()
        cur = {kv[i]: float(kv[i + 1]) for i in range(0, len(kv), 2)}
        cur["round"] = int(m.group(1))
        if cur["round"] > 0:
            rows[arm].append(cur)
        continue
    m = re.match(r"\s+stage (\S+)\s+cpu_ms\s+(\S+)\s+wall_ms\s+(\S+)\s+count\s+(\d+)", line)
    if m and cur is not None:
        cur["cpu:" + m.group(1)] = float(m.group(2))
        cur["wall:" + m.group(1)] = float(m.group(3))

med = lambda arm, k: st.median(r[k] for r in rows[arm])
for a in sorted(rows):
    r = rows[a]
    print(f"arm {a}: n={len(r)} api {med(a,'api_ms'):.1f} ms  user {med(a,'user_ms'):.1f}  sys {med(a,'sys_ms'):.1f}"
          f"  in-API core-ms {st.median(x['user_ms']+x['sys_ms'] for x in r):.1f}  minflt {med(a,'minflt'):.0f}"
          f"  busy cores {st.median((x['user_ms']+x['sys_ms'])/x['api_ms'] for x in r):.2f}  drop {med(a,'drop_ms'):.1f}  rss_MiB {med(a,'rss_kib')/1024:.0f}  huge_MiB {med(a,'huge_kib')/1024:.0f}")
    stages = [k[4:] for k in r[0] if k.startswith("cpu:")]
    tot = st.median(x["user_ms"] + x["sys_ms"] for x in r)
    if any(x.get("cpu:worker_total", 0) for x in r):
        for s in stages:
            c = med(a, "cpu:" + s)
            if c >= 0.5:
                print(f"    {s:12} cpu {c:8.1f} ms  {100*c/tot:5.1f}%   wall {med(a,'wall:'+s):8.1f}")
