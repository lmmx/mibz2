#!/usr/bin/env python3
"""screen.py EXE FILE WORKERS ROUNDS OUT.jsonl ARM...: paired, rotated, one fresh process a call.
Prints geometric-mean call-time ratios to the first arm with 95% t intervals."""
import json
import math
import statistics as st
import subprocess
import sys

exe, file, workers, rounds, raw, *arms = sys.argv[1:]
n = int(rounds)
T = {4: 3.182, 6: 2.571, 8: 2.365, 10: 2.262, 12: 2.201, 16: 2.131, 20: 2.093, 24: 2.069}[n]
rows = {a: [] for a in arms}
with open(raw, "a") as f:
    for r in range(n):
        order = arms[r % len(arms):] + arms[: r % len(arms)]
        for a in order[::-1] if r % 2 else order:
            row = json.loads(subprocess.run([exe, file, a, workers], check=True, capture_output=True, text=True).stdout)
            assert row["out"] == "some", row
            rows[a].append(row)
            f.write(json.dumps(row | {"round": r, "file": file.split("/")[-1], "exe": exe}) + "\n")
print(file.split("/")[-1], exe)
for a in arms:
    d = [math.log(x["ms"] / y["ms"]) for x, y in zip(rows[a], rows[arms[0]])]
    m, h = st.mean(d), T * st.stdev(d) / math.sqrt(n) if a != arms[0] else 0
    med = lambda k: st.median(x[k] for x in rows[a])
    print(f"  {a:4} ms {med('ms'):6.1f} free {med('free'):5.1f} user {med('user'):7.1f} sys {med('sys'):6.1f} flt {med('flt'):7.0f} rss {med('rss'):6.0f} "
          f"waits {med('waits'):4.0f} {med('wait_ms'):5.1f} ms  {math.exp(m):.4f} [{math.exp(m-h):.4f}, {math.exp(m+h):.4f}] wins {sum(x < 0 for x in d)}/{n}")
