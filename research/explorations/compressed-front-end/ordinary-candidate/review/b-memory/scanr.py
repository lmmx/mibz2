"""scanr.py ROUTE WORKERS FILE..: 7 runs of every file, 31 of those above 5% by both, for the candidate and for shipped against itself"""
import subprocess, sys, re, os
from statistics import median
r, w, fs = sys.argv[1], sys.argv[2], sys.argv[3:]
def go(t, f, n):
    a, b = [], []
    for _ in range(n):
        o = subprocess.run([f"./bin/{t}", "files", r, w, f], capture_output=True, text=True).stdout.splitlines()
        m = re.search(r"% (\d+) (\d+)", o[-1]); a.append(int(m[1])); b.append(int(m[2]))
    return median(b) / median(a) * 100 - 100, max(b) / max(a) * 100 - 100, median(a), median(b)
hit = {"tool": [], "tool-null": []}
for t in hit:
    for f in fs:
        x = go(t, f, 7)
        if x[0] > 5 and x[1] > 5: hit[t].append(f)
    print(t, r, w, f"{len(fs)} files, above by both in 7 runs: {len(hit[t])}", flush=True)
for t in hit:
    for f in hit[t]:
        x = go(t, f, 31); print(f"  {t} 31 runs {x[0]:+.2f}% {x[1]:+.2f}% {x[2]} {x[3]}", f.replace("/home/user/mibz2/target/", ""), flush=True)
