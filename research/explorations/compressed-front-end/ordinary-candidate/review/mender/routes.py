"""routes.py ROUTE WORKERS RUNS FILE..: a first look, shipped and this decoder in turn, a process for each run; then 31 runs of what is above +5% by the median or
the highest, with shipped against itself beside it (each.py)"""
import subprocess, sys
from statistics import median
r, w, n, files = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4:]
T = "/home/user/mibz2/target/cfe-text/w/bin/tool"
rows = []; ends = 0
for f in files:
    v = [[], []]; e = set()
    for i in range(n):
        for k in ((0, 1), (1, 0))[i % 2]:
            o = subprocess.run([T, "one", str(k), r, w, f], capture_output=True, text=True).stdout.split(" ", 1)
            v[k].append(int(o[0])); e.add(o[1])
    ends += len(e) != 1
    if len(e) != 1: print("ends", f, e, flush=True)
    rows.append((100 * median(v[1]) / median(v[0]) - 100, 100 * max(v[1]) / max(v[0]) - 100, f))
over = [f for a, b, f in rows if a > 5 or b > 5]
print(f"{r}, {w} workers, {n} runs, {len(files)} files: {ends} of different ends; median above 5%: {sum(a > 5 for a, b, f in rows)}, highest above 5%: {sum(b > 5 for a, b, f in rows)}, both {sum(a > 5 and b > 5 for a, b, f in rows)}; mean of the medians {sum(a for a, b, f in rows) / len(rows):+.2f}%", flush=True)
if over: subprocess.run([sys.executable, "/home/user/mibz2/target/cfe-text/w/each.py", r, w, "31", *over])
