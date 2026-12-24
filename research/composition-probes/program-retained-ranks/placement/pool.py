"""The rule over saved logs: pool.py LOG... (only EPYC 9V45 jobs are pooled)"""
import json, math, statistics as st, sys

rows = [json.loads(l.split("ROWS ", 1)[1]) for f in sys.argv[1:] for l in open(f) if "ROWS {" in l]
rows = [r for r in rows if "EPYC 9V45" in r["cpu"]]
out = {}
for threads in (1, 2):
    sel = [r for r in rows if r["threads"] == threads]
    for a, b in (("head", "base"), ("head64", "base64"), ("base64", "base"), ("head64", "head")):
        q = [math.log(x / y) for r in sel for x, y in zip(r["wall"][a], r["wall"][b])]
        if not q:
            continue
        m, e = st.mean(q), 1.96 * st.stdev(q) / math.sqrt(len(q))
        out[threads, a, b] = lo, hi = math.exp(m - e), math.exp(m + e)
        print(f"random {threads}T {a}/{b} {math.exp(m):.4f} [{lo:.4f}, {hi:.4f}] {len(sel)} jobs, {len(q)} rounds")
if not rows:
    print("VERDICT Unresolved: no EPYC 9V45")
else:
    (lo, hi), (lo64, hi64) = out[1, "head", "base"], out[1, "head64", "base64"]
    print("VERDICT", "The feature" if lo64 > 1.02 else "No loss" if hi < 1.03
          else "Placement" if lo > 1.03 and hi64 < 1.02 else "Unresolved")
