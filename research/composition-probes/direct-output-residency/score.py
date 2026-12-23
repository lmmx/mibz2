import json, sys, math, statistics as st

rows = [json.loads(l) for f in sys.argv[1:] for l in open(f)]
arms = sorted({r["arm"] for r in rows})
by = {(r["round"], r["arm"]): r for r in rows}
for a in arms:
    rs = [r for r in rows if r["arm"] == a]
    q = [
        (math.log(by[k, a]["ms"] / by[k, arms[0]]["ms"]))
        for k in sorted({r["round"] for r in rows})
        if (k, a) in by and (k, arms[0]) in by
    ]
    m = st.mean(q)
    se = st.stdev(q) / len(q) ** 0.5 if len(q) > 1 else 0
    print(
        a,
        "ms",
        round(st.median(r["ms"] for r in rs), 1),
        "user",
        round(st.median(r["user"] for r in rs)),
        "sys",
        round(st.median(r["sys"] for r in rs)),
        "ratio %.4f [%.4f, %.4f] n=%d wins %d"
        % (
            math.exp(m),
            math.exp(m - 2.0 * se),
            math.exp(m + 2.0 * se),
            len(q),
            sum(x < 0 for x in q),
        ),
    )
