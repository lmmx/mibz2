"""each.py ROUTE WORKERS RUNS FILE..: a process for each run, shipped, candidate and shipped again in turn, the first of them changing"""
import subprocess, sys
from statistics import median
r, w, n = sys.argv[1], sys.argv[2], int(sys.argv[3])
for f in sys.argv[4:]:
    v = [[], [], []]; e = set()
    for i in range(n):
        for j in range(3):
            k = (i + j) % 3; o = subprocess.run(["/home/user/mibz2/target/cfe-text/w/bin/tool", "one", "01"[k == 1], r, w, f], capture_output=True, text=True).stdout.split(" ", 1); v[k].append(int(o[0])); e.add(o[1])
    a, b, c = v; p = lambda x: f"{median(x)/median(a)*100-100:+.2f}% {max(x)/max(a)*100-100:+.2f}%"
    print(r, w, n, "candidate", p(b), " shipped again", p(c), " medians", median(a), median(b), "highest", max(a), max(b), "one end" if len(e) == 1 else e, f.split("/")[-1], flush=True)
