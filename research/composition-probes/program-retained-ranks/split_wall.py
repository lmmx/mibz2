"""The i9 run's process wall split into the decode call and the rest: split_wall.py RUN_DIR.
Written after the verdict; it judges nothing. Paired ratios, geometric mean, 95% t interval, 12 rounds.
"""

import collections, json, math, statistics as st, sys

for b in ("default", "jcc32"):
    by = collections.defaultdict(dict)
    for line in open(f"{sys.argv[1]}/runs-{b}.jsonl"):
        r = json.loads(line)
        r["outside"] = r["wall"] - r["api_s"]
        arm = "ranks" if f"{b}-ranks/" in r["arm"] else "base"
        by[r["corpus"]].setdefault(r["round"], {})[arm] = r
    for c, d in by.items():
        out = []
        for k in ("wall", "api_s", "outside", "verify_s", "cpu"):
            q = [math.log(d[i]["ranks"][k] / d[i]["base"][k]) for i in sorted(d)]
            m, h = st.mean(q), 2.201 * st.stdev(q) / len(q) ** 0.5
            ms = 1e3 * st.median(d[i]["base"][k] for i in d)
            lo, hi = math.exp(m - h), math.exp(m + h)
            out.append(f"{k} {ms:.0f}ms {math.exp(m):.3f}[{lo:.3f},{hi:.3f}]")
        print(b, c, "|".join(out))
