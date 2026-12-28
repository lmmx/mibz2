"""big.py ROUTE WORKERS FILE: each program's requests of 100,000 bytes or more up to its peak, and what of them is held at the peak"""
import subprocess, sys, os, re, collections
o = subprocess.run(["nice", "w/bin/tool", "log", sys.argv[3], sys.argv[2]], env={**os.environ, "ROUTE": sys.argv[1]}, capture_output=True, text=True).stdout
for part in o.split("== ")[1:]:
    ls = part.split("\n"); ev = [re.match(r"(\w+) (\d+) -> (\d+)  held (-?\d+)", l) for l in ls[1:] if l]; ev = [(g[1], int(g[2]), int(g[3]), int(g[4])) for g in ev]
    top = max(range(len(ev)), key=lambda i: ev[i][3]); live = collections.Counter(); seq = []
    for i, (k, a, b, h) in enumerate(ev[:top + 1]):
        if a >= 2000 and live[a] > 0: live[a] -= 1
        if b: live[b] += 1
        if max(a, b) >= 100_000: seq.append(f"{k[0]}{a // 1000}>{b // 1000}@{h / 1e6:.1f}")
    print(ls[0]); print("  ", " ".join(seq)); print("   at the peak:", " ".join(f"{b}x{c}" for b, c in sorted(live.items(), reverse=True) if c and b >= 50_000))
