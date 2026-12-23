#!/usr/bin/env python3
"""score_sequence.py ROWS.jsonl : each arm against `fresh`, paired by round."""

import json
import statistics as st
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "bench"))
from release_preflight import paired_ratio_ci  # noqa: E402

g, seen = defaultdict(dict), defaultdict(set)
for line in open(sys.argv[1]):
    r = json.loads(line)
    g[r["build"], r["order"]][r["round"], r["arm"]] = r
    for c in r["calls"]:
        seen[c["file"]].add((c["out"], c["hash"]))
assert all(len(v) == 1 for v in seen.values()), "outputs differ"
total = lambda r: sum(c["call_ms"] + c["free_ms"] for c in r["calls"]) + r["last_free_ms"]  # noqa: E731
s = lambda t: "{:.3f} [{:.3f}, {:.3f}]".format(*t)  # noqa: E731
print(
    "| build | order | arm | total ms | total ratio | first call ratio | later calls ratio | refused | peak RSS MiB |"
)
print("|---|---|---|--:|---|---|---|--:|--:|")
for (b, o), d in sorted(g.items()):
    n = sorted({k[0] for k in d})
    for a in ("fresh", "into", "roomy"):
        v, z = [d[i, a] for i in n], [d[i, "fresh"] for i in n]
        q = lambda f: paired_ratio_ci([f(x) for x in v], [f(x) for x in z])  # noqa: E731
        first = q(lambda r: r["calls"][0]["call_ms"])
        later = q(lambda r: sum(c["call_ms"] for c in r["calls"][1:]))
        text = [s(x) for x in (q(total), first, later)] if a != "fresh" else ["1"] * 3
        bad = {sum(c["refused"] for c in x["calls"]) for x in v}
        print(
            f"| {b} | {o} | {a} | {st.median(map(total, v)):.0f} | {' | '.join(text)} | "
            f"{max(bad)} | {max(x['hwm_kib'] for x in v) / 1024:.0f} |"
        )
