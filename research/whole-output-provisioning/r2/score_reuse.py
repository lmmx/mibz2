#!/usr/bin/env python3
"""score_reuse.py REUSE.jsonl : the factorial against the all-fresh arm, paired by round."""

import json
import statistics as st
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "bench"))
from release_preflight import paired_ratio_ci  # noqa: E402

ARMS = ["0", "P", "B", "S", "W", "BS", "BW", "SW", "BSW"]
g = defaultdict(dict)
hashes = defaultdict(set)
for line in open(sys.argv[1]):
    r = json.loads(line)
    first, *rest = r["passes"]
    m = {k: st.median(p[k] for p in rest) for k in first}
    g[r["corpus"], r["build"]][r["round"], r["arm"]] = (first, m, r["rss_kb"])
    hashes[r["corpus"]].add(r["hash"])
    assert r["provision_failed"] == 0
assert all(len(h) == 1 for h in hashes.values()), hashes
for (c, b), d in sorted(g.items()):
    rounds = sorted({k[0] for k in d})
    assert set(d) == {(r, a) for r in rounds for a in ARMS}, "incomplete"
    print(f"\n### {c}, {b} build, {len(rounds)} rounds\n")
    print(
        "| arm | first call ms | first ratio | repeat ms | repeat ratio | sys ms, repeat | faults, repeat | free ms | peak RSS MiB |"
    )
    print("|---|--:|---|--:|---|--:|--:|--:|--:|")
    save = {}
    for a in ARMS:
        v = [d[r, a] for r in rounds]
        z = [d[r, "0"] for r in rounds]
        f = paired_ratio_ci([x[0]["call_ms"] for x in v], [x[0]["call_ms"] for x in z])
        q = paired_ratio_ci([x[1]["call_ms"] for x in v], [x[1]["call_ms"] for x in z])
        save[a] = 1 - q[0]
        med = lambda i, k: st.median(x[i][k] for x in v)  # noqa: E731
        s = lambda t: "{:.3f} [{:.3f}, {:.3f}]".format(*t) if a != "0" else "1"  # noqa: E731
        print(
            f"| {a} | {med(0, 'call_ms'):.1f} | {s(f)} | {med(1, 'call_ms'):.1f} | {s(q)} | "
            f"{med(1, 'sys_ms'):.0f} | {med(1, 'minflt'):.0f} | {med(1, 'free_ms'):.1f} | {max(x[2] for x in v) / 1024:.0f} |"
        )
    diff = st.median(d[r, "0"][1]["call_ms"] - d[r, "B"][1]["call_ms"] for r in rounds)
    print(
        f"\nBuffer alone is {save['B'] / save['BSW']:.0%} of keeping everything; matched memory cost {diff:.1f} ms a call."
    )
