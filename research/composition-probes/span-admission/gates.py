"""Check the complete VM screen against FORECAST.md, before rounding.
This is a screening report. It cannot score an i9 attempt.
"""
import itertools
import json
import math
from pathlib import Path
import statistics as st
import sys

from inputs import HASH

path = Path(sys.argv[1])
rows = [json.loads(x) for x in path.read_text().splitlines()]
rounds, student, diag = {440: (6, 2.570582, 8), 876: (12, 2.200985, 12)}[len(rows)]
sizes = {}
for row in rows:
    assert row["hash"] == HASH[row["name"]] and not row["err"]
    assert row["out"] == sizes.setdefault(row["name"], row["out"]) > 0
    assert all(math.isfinite(row[k]) and row[k] > 0 for k in ("wall", "last_byte_s", "cpu", "rss_kb"))
assert all(row["r"] < 0 for row in rows[:diag])
data = {}
for i in range(diag, len(rows), 2):
    a, b = rows[i:i+2]
    assert a["order"] == 0 and b["order"] == 1
    assert {a["role"], b["role"]} == {"stock", "cand"}
    key = tuple(a[k] for k in ("name", "t", "layout", "r"))
    assert key == tuple(b[k] for k in ("name", "t", "layout", "r"))
    assert key not in data and a["phys"] == b["phys"] == 4
    data[key] = {x["role"]: x for x in (a, b)}
print(f"{len(rows)} exact output checks, {len(data)} pairs, {rounds} rounds")
print("bytes", sizes)
print("4T pooled ratio and 95% t interval for CPU and wall, then median process GB/s by role")
failed = []
for name, t in itertools.product(HASH, [4, 2]):
    def stat(k, layouts="DJ"):
        logs = []
        for r in range(rounds):
            pairs = [data[name, t, layout, r] for layout in layouts]
            logs.append(st.mean(math.log(x["cand"][k] / x["stock"][k]) for x in pairs))
        m = st.mean(logs)
        e = student * st.stdev(logs) / math.sqrt(rounds)
        return [math.exp(x) for x in (m, m-e, m+e)]

    for layout in "DJ":
        assert sum(data[name,t,layout,r]["cand"]["order"] for r in range(rounds)) == rounds//2
        if name == "wikidata" and t == 4 and stat("wall", layout)[0] >= 1:
            failed.append(f"{name} at {t}T {layout} missed primary gain")
    wall, low, high = stat("wall")
    if t == 4:
        rates = [sizes[name]/1e9/st.median(data[name,t,l,r][role]["wall"]
                 for l in "DJ" for r in range(rounds)) for role in ("stock","cand")]
        print(name, *(round(q,4) for q in (*stat("cpu"),wall,low,high,*rates)))
        if name == "text":
            last = stat("last_byte_s")
            if last[0] > 1.03 and last[1] > 1:
                failed.append("text at 4T last byte")
    if name in ("wikidata", "wikidata-x4"):
        if low > 1:
            failed.append(f"{name} at {t}T resolved loss")
    elif wall > (1.05 if t == 4 else 1.03) and low > 1:
        failed.append(f"{name} at {t}T wall")
print("Timing objections", failed)
print("Check scratch, correctness, review and physical gates separately.")
