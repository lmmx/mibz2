"""Geometric-mean ratios to the 0.5.43 chase, from `CH` lines on standard input."""

import sys, math

r = [list(map(int, l.split()[1:])) for l in sys.stdin if l.startswith("CH ")]
r = [q for q in r if max(q) < 1 << 60]
o = f"{len(r)} blocks, old {sum(q[0] for q in r) / len(r) / 1e3:.0f}k cyc:"
for v, n in ((1, "same"), (2, "new"), (3, "split"), (4, "keep+drain")):
    x = [math.log(q[v] / q[0]) for q in r]
    k = len(x)
    m = sum(x) / k
    s = (sum((a - m) ** 2 for a in x) / (k - 1) / k) ** 0.5
    o += f" {n} {math.exp(m):.4f} [{math.exp(m - 2 * s):.4f},{math.exp(m + 2 * s):.4f}]"
print(o)
