"""read_ext.py FILE: each cell's geometric mean over passes, 95% t interval over passes (n = 8)."""

import collections
import math
import re
import statistics as st
import sys

cells = collections.defaultdict(list)
for line in open(sys.argv[1]):
    m = re.match(r"(\S+) consumer=(\d) (\S+).* off +(\S+) on +(\S+) ms ratio (\S+)", line)
    cells[m[1], m[2], m[3].split(".")[0]].append((float(m[6]), float(m[4])))


def show(q):
    """Geometric mean and interval of the logs `q`."""
    m, e = st.mean(q), 2.365 * st.stdev(q) / math.sqrt(len(q))
    return f"{math.exp(m):.4f} [{math.exp(m - e):.4f}, {math.exp(m + e):.4f}]"


for (w, c, f), v in sorted(cells.items()):
    assert len(v) == 8
    print(
        f"{w:13} consumer={c} {f:4} off {st.median(x[1] for x in v):6.1f} ms  {show([math.log(x[0]) for x in v])}"
    )
arms = sorted({k[:2] for k in cells})
print("three inputs together, by pass")
g = {
    a: [st.mean(math.log(cells[(*a, f)][p][0]) for f in ("x1", "c03", "c04")) for p in range(8)]
    for a in arms
}
for a in arms:
    print(f"{a[0]:13} consumer={a[1]}  {show(g[a])}")
print("one factor switched, ratio of ratios")
for n, a, b in (
    ("consumer, #3994", ("3994", "1"), ("3994", "0")),
    ("consumer, #3989", ("3989", "1"), ("3989", "0")),
    ("wiring, none", ("3989", "0"), ("3994", "0")),
    ("wiring, reads", ("3989", "1"), ("3994", "1")),
    ("route, #3989", ("3989-as-timed", "1"), ("3989", "1")),
):
    per = " ".join(
        f"{f} {math.exp(st.mean(math.log(x[0] / y[0]) for x, y in zip(cells[(*a, f)], cells[(*b, f)]))):.3f}"
        for f in ("x1", "c03", "c04")
    )
    print(f"{n:16} {show([x - y for x, y in zip(g[a], g[b])])}  {per}")
