import json, sys, math, statistics as st, random

rows = [json.loads(l) for l in open(sys.argv[1])]
key = sys.argv[2] if len(sys.argv) > 2 else "wall"
d = {}
for r in rows:
    arm = "cand" if r["arm"] == "mibz2" else "base"
    d.setdefault((r["corpus"], r["threads"]), {}).setdefault(r["round"], {})[arm] = r
random.seed(1)
for (c, t), rr in sorted(d.items()):
    lr = [
        math.log(v["cand"][key] / v["base"][key])
        for v in rr.values()
        if "cand" in v and "base" in v
    ]
    hs = {v["cand"]["hash"] == v["base"]["hash"] for v in rr.values()}
    m = st.mean(lr)
    se = st.stdev(lr) / math.sqrt(len(lr))
    bs = sorted(st.mean(random.choices(lr, k=len(lr))) for _ in range(4000))
    bm = st.median([v["base"][key] for v in rr.values()])
    print(
        f"{c:8s} {t}T n={len(lr)} {key} ratio {math.exp(m):.4f} t-CI [{math.exp(m - 2.2 * se):.4f},{math.exp(m + 2.2 * se):.4f}] base_med {bm:.4f} hash_eq {hs}"
    )
