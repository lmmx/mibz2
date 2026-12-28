"""each3.py ROUTE WORKERS RUNS FILE..: a process for each run, in turn: shipped, shipped again, the tree that the reviewers had, this decoder; median and highest against shipped"""
import subprocess, sys
from statistics import median
r, w, n = sys.argv[1], sys.argv[2], int(sys.argv[3]); B = "/home/user/mibz2/target/cfe-text/w/bin/"
P = [("shipped", "tool", "0"), ("again", "tool", "0"), ("before", "tool-before", "1"), ("now", "tool", "1")]
for f in sys.argv[4:]:
    v = [[] for _ in P]; e = set()
    for i in range(n):
        for j in range(len(P)):
            k = (i + j) % len(P); o = subprocess.run([B + P[k][1], "one", P[k][2], r, w, f], capture_output=True, text=True).stdout.split(" ", 1); v[k].append(int(o[0])); e.add(o[1])
    a = v[0]; print(r, w, n, f"{f.split('/')[-1]}: shipped {median(a) / 1e6:.2f} {max(a) / 1e6:.2f};", "; ".join(f"{P[k][0]} {median(v[k]) / median(a) * 100 - 100:+.1f} {max(v[k]) / max(a) * 100 - 100:+.1f}%" for k in (1, 2, 3)), "" if len(e) == 1 else e, flush=True)
