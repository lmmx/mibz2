import json, math, sys, statistics as st

res = json.load(open(sys.argv[1]))
T95, T99 = 2.145, 2.977  # Student t, df = 14 (n = 15)
gain = reg = mem = False
lines = []
for key, rows in res.items():
    a, c, t = key.split("|")
    lr = [math.log(x["cand"][0] / x["base"][0]) for x in rows]
    n = len(lr)
    mu = st.mean(lr)
    se = st.stdev(lr) / math.sqrt(n)
    lo95, hi95 = math.exp(mu - T95 * se), math.exp(mu + T95 * se)
    lo99, hi99 = math.exp(mu - T99 * se), math.exp(mu + T99 * se)
    wl = [math.log(x["cand"][1] / x["base"][1]) for x in rows]
    wmu = st.mean(wl)
    wse = st.stdev(wl) / math.sqrt(n)
    rss = st.median(x["cand"][2] / x["base"][2] for x in rows)
    fb = st.median(x["base"][3] for x in rows)
    fc = st.median(x["cand"][3] for x in rows)
    g = a == "b" and c.startswith("m_") and hi95 < 1.0
    r = a == "a" and lo99 > 1.0
    m = rss > 1.01
    gain |= g
    reg |= r
    mem |= m
    lines.append(
        f"| {a} | {c} | {t[1:]} | {math.exp(mu):.3f} [{lo95:.3f}, {hi95:.3f}] | [{lo99:.3f}, {hi99:.3f}] | {math.exp(wmu):.3f} [{math.exp(wmu - T95 * wse):.3f}, {math.exp(wmu + T95 * wse):.3f}] | {rss:.3f} | {fb:.0f} → {fc:.0f} | {1000 * st.median(x['base'][0] for x in rows):.0f} |{' GAIN' if g else ''}{' REG' if r else ''}{' MEM' if m else ''}"
    )
print(
    "| alloc | corpus | t | CPU ratio [95%] | 99% | wall ratio [95%] | RSS med ratio | minflt base → cand | base CPU ms | flag |"
)
print("|---|---|---|---|---|---|---|---|---|---|")
print("\n".join(lines))
print(f"\nclause 1 gain: {gain}; clause 2 default-glibc loss: {reg}; clause 3 memory: {mem}")
print("VERDICT:", "ADOPT (clauses 1-3; 4-5 separately)" if gain and not reg and not mem else "STOP")
