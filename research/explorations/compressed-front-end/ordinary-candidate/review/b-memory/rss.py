"""rss.py WORKERS RUNS FILE..: kB resident at most of a process each (the two programs of peaks.py), in turn"""
import os, sys
from statistics import median, mean
B = "/home/user/mibz2/target/cfe-text/b-memory/mem/bin/peaks-"
def one(n, w, f):
    p = os.fork()
    if p == 0:
        os.dup2(os.open("/dev/null", os.O_WRONLY), 1); os.execv(B + n, [B + n, w, "1", f])
    return os.wait4(p, 0)[2].ru_maxrss
w, n, fs = sys.argv[1], int(sys.argv[2]), sys.argv[3:]; r = []
for f in fs:
    v = {"stock": [], "ours": [], "null": []}
    for i in range(n):
        for j in range(3): k = ("stock", "ours", "null")[(i + j) % 3]; v[k].append(one(k, w, f))
    a = v["stock"]; r.append([x for k in ("ours", "null") for x in (median(v[k]) / median(a) * 100 - 100, max(v[k]) / max(a) * 100 - 100)] + [median(a), median(v["ours"]), f.split("/")[-1]])
r.sort(reverse=True)
print(f"{w} workers, {n} runs, {len(fs)} files: mean {mean(x[0] for x in r):+.2f}%, above 5% by both {sum(x[0] > 5 and x[1] > 5 for x in r)}; shipped again {sum(x[2] > 5 and x[3] > 5 for x in r)}")
for x in r[:4]: print("   %+.2f%% %+.2f%%  shipped again %+.2f%% %+.2f%%  median %d %d kB %s" % tuple(x))
