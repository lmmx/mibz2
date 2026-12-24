"""Ratio of median walls against bzip2 -9 per corpus and t, 95% bootstrap CI over
per-round pairs (2000 resamples), and the frozen MATERIAL verdict (rule.txt)."""

import json, random, statistics as st, sys, collections

rows = [json.loads(l) for l in open(sys.argv[1])]
w = collections.defaultdict(dict)
for r in rows:
    w[(r["file"], r["t"])][r["round"]] = r["wall"]
rng = random.Random(1)
print(f"{'file':18} t  median_ms  ratio  [95% CI]  verdict")
for f, t in sorted(w):
    c = f.split(".")[0]
    ref = w[(f"{c}.bzip2.bz2", t)]
    x = w[(f, t)]
    rounds = sorted(set(ref) & set(x))
    ratio = st.median(x[i] for i in rounds) / st.median(ref[i] for i in rounds)
    bs = []
    for _ in range(2000):
        s = [rng.choice(rounds) for _ in rounds]
        bs.append(st.median(x[i] for i in s) / st.median(ref[i] for i in s))
    bs.sort()
    lo, hi = bs[49], bs[1949]
    mat = (lo > 1 or hi < 1) and abs(ratio - 1) >= 0.10
    print(
        f"{f:18} {t}  {st.median(x.values()) * 1e3:8.1f}  {ratio:.3f} [{lo:.3f}, {hi:.3f}]  {'MATERIAL' if mat else 'null'}"
    )
