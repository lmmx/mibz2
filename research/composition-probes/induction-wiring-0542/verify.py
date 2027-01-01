"""Offline integrity check. Run inside the evidence directory with Python 3.12."""
import csv
import hashlib
import json
import subprocess
import sys
from collections import Counter
from pathlib import Path

def rows(path):
    return [json.loads(line) for line in Path(path).read_text().splitlines()]

def table(path):
    return list(csv.DictReader(Path(path).read_text().splitlines(), delimiter="\t"))

def regenerate(path, *cmd):
    assert subprocess.check_output([sys.executable, *cmd]) == Path(path).read_bytes(), path

audit = json.loads(Path("audit.json").read_text())
assert hashlib.sha256(Path("IW.patch").read_bytes()).hexdigest() == audit["patch"]
for arm in ("base", "IW"):
    for layout in "DJ":
        driver = audit["drivers"][arm + "-" + layout]
        assert (driver["mibz2_unfused_32b_crossings"] == 0) == (layout == "J")
assert len(set(d["sha256"] for d in audit["drivers"].values())) == 4
parity = [s.split() for s in Path("parity.log").read_text().splitlines()]
assert len(parity) == 32
for layout in "DJ":
    for arm in ("base", "IW"):
        for name, record in audit["inputs"].items():
            if name != "x4":
                assert [layout, arm, name, "7", str(record["decoded_bytes"])] in parity
assert len({r[-1] for r in parity if r[2:5] == ["69","malformed","cases"]}) == 1
errors = [s.split("\t") for s in Path("errors.tsv").read_text().splitlines()]
assert len(errors) == 483
assert Counter(int(s[0]) for s in errors) == {i: 7 for i in range(69)}

plan = {(n, "direct"): 4 for n in ("text","records","pattern","runs","random")}
plan["x4","direct"] = 6
for n in ("wiki", "h06"):
    plan[n,"direct"] = 12
    for api in ("whole","one","stream","memory"):
        plan[n,api] = 6
expected = {(n,a,l,i) for (n,a),count in plan.items() for l in "DJ" for i in range(count)}
seen = set()
first = Counter()
hashes = {"wiki":"7c8f9ec6cf35f47a", "h06":"27d8fdfe8a3cb025"}
data = rows("IW.jsonl")
assert len(data) == 392
for x,y in zip(data[::2],data[1::2],strict=True):
    def key(r):
        return (r["file"],r["api"],r["layout"],r["pair"])
    k = key(x)
    assert k == key(y) and k not in seen
    seen.add(k)
    assert {x["arm"],y["arm"]} == {"base","IW"}
    first[k[:3],x["arm"]] += 1
    for r in (x,y):
        assert r["rss_kib"] > 0 and len(r["calls"]) == 2
        for i,c in enumerate(r["calls"]):
            assert c["call"] == i and c["ms"] > 0
            assert c["hash"] == hashes.setdefault(k[0], c["hash"])
assert seen == expected
for n,a,l,i in expected:
    assert first[(n,a,l),"base"] * 2 == plan[n,a]
clock = rows("clocks.jsonl")
assert len(clock) == 64
assert {(i,n,l,a) for i,n,l,a,_,_ in clock} == {
    (i,n,l,a) for i in range(8) for n in ("wiki","h06") for l in "DJ" for a in ("base","IW")}
for i,n,l,a,t,calls in clock:
    assert len(t) == len(calls) == 2
    assert all(c["hash"] == hashes[n] for c in calls)
regenerate("wall.tsv", "report.py", "IW")
regenerate("stage.tsv", "stage_wall.py")
regenerate("prices.tsv", "prices.py")
regenerate("sites.tsv", "sites.py")
timing = table("wall.tsv")
assert len(timing) == 32
print("Verified 196 balanced pairs, 32 diagnostic pairs, error and parity record counts and four reports.")
for r in timing:
    if r["api"]=="direct" and r["file"]=="wiki":
        print(r["layout"], "wiki direct ratio", r["ratio"], "target <=0.95")
