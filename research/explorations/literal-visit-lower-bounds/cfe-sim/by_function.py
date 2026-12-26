"""Model cycles by function: `sim TRACE annotate=1` on stdin, the traced binary as the argument."""
import bisect
import collections
import re
import subprocess
import sys

syms = []
for l in subprocess.run(["nm", "-C", "--defined-only", sys.argv[1]], capture_output=True, text=True).stdout.splitlines():
    a, t, n = l.split(" ", 2)
    if t in "tTwW":
        syms.append((int(a, 16), n))
syms.sort()
keys = [s[0] for s in syms]
base = 0x108000
tot = collections.defaultdict(lambda: [0.0, 0, 0])
for l in sys.stdin:
    m = re.match(r"\s*([0-9a-f]+)\s+(\d+)\s+([\d.]+)\s+(\d+)\s", l)
    if not m or len(l) < 30 or "|" in l[40:] and "[" in l[60:] and l.startswith("   10"):
        continue
    if re.match(r"\s*\d+\s+\d+\s+\d+\s+\d+\s+[\d.]+\s", l):
        continue
    a, n, c, miss = int(m[1], 16), int(m[2]), float(m[3]), int(m[4])
    k = bisect.bisect(keys, a - base) - 1
    name = syms[k][1] if 0 <= k and a < 0x4000000 else "libc"
    t = tot[name[:90]]
    t[0] += n * c
    t[1] += n
    t[2] += miss
for k, v in sorted(tot.items(), key=lambda x: -x[1][0])[:22]:
    print(f"{v[0]:12.0f} {v[1]:10d} {v[2]:7d}  {k}")
