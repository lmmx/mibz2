"""Per-cell paired wall ratios from the v0.5.23 release-preflight bundle.

Usage: python3 -I analyse.py <extracted bundle dir>/runs.jsonl
Bundle: origin/evidence d82e1a34, release-preflight/20261130T141350Z.tar.gz,
sha256 1b074865def0b0ce4d41b94aa81688df314cc75af77888d6b3955dc65becb029.
Prints the geometric-mean candidate/base wall ratio per (corpus, threads) with a normal 95%
half-width on the log scale, the base median wall, the ratio with the single worst round
dropped, and the familywise false-fail probability of the frozen per-cell rule.
"""

import collections
import json
import math
import statistics as st
import sys

rows = [json.loads(line) for line in open(sys.argv[1])]
pairs = collections.defaultdict(dict)
for r in rows:
    pairs[(r["corpus"], r["threads"], r["round"])][r["arm"] == "mibz2"] = r
cells = sorted({(c, t) for c, t, _ in pairs})
print("corpus   T   ratio  +-95%   base_ms  drop_worst")
for c, t in cells:
    ps = [pairs[(c, t, k)] for k in range(12) if len(pairs.get((c, t, k), {})) == 2]
    lr = [math.log(p[True]["wall"] / p[False]["wall"]) for p in ps]
    half = 1.96 * st.stdev(lr) / math.sqrt(len(lr))
    base = 1000 * st.median(p[False]["wall"] for p in ps)
    drop = math.exp(st.mean(sorted(lr)[:-1]))
    print(f"{c:8} {t:2}  {math.exp(st.mean(lr)):.3f}  {half:.3f}  {base:7.1f}  {drop:.3f}")
primary = sum(1 for c, _ in cells if c in ("wikidata", "text"))
print(
    f"primary cells judged: {primary}; P(>=1 false FAIL | exact null, independent cells, "
    f"one-sided 2.5% each) = {1 - 0.975**primary:.2f}"
)
