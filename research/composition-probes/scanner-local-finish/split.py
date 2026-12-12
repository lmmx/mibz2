"""Descriptive bookkeeping on verified measurements. No second decision."""

from collections import Counter
from math import isclose
from pathlib import Path
from statistics import geometric_mean, median
import json
import sys

rows = [json.loads(x) for x in (Path(sys.argv[1]) / "runs.jsonl").read_text().splitlines()]
assert len(rows) == 240


def workers(r):
    names = set(r["observed_threads"].split())
    return sum(name.startswith("mibz2-") and name[6:].isdigit() for name in names)


def compare(pairs, verbose):
    wall, cpu, occupancy, delta, work, use, place = [], [], [], [], [], [], []
    for send, here in pairs:
        sw, sc = (send[k]*1000 for k in ["wall", "cpu"])
        hw, hc = (here[k]*1000 for k in ["wall", "cpu"])
        su, hu = sc/sw, hc/hw
        a = (sc-hc)*(1/su+1/hu)/2
        b = (sc+hc)*(1/su-1/hu)/2
        assert isclose(sw-hw, a+b, abs_tol=1e-9)
        delta.append(sw-hw)
        work.append(a)
        use.append(b)
        wall.append(sw/hw)
        cpu.append(sc/hc)
        occupancy.append(hu/su)
        place.append("S" if rows.index(send) < rows.index(here) else "H")
    gm = geometric_mean
    assert isclose(gm(wall), gm(cpu)*gm(occupancy))
    print(len(pairs), *(round(gm(v), 4) for v in (wall, cpu, occupancy)),
          *(sum(x > 1 for x in v) for v in (wall, cpu, occupancy)))
    if not verbose:
        return
    print("  Send - Here ms, mean difference and symmetric terms (CPU, concurrency)",
          *(round(sum(x)/len(x), 3) for x in (delta, work, use)))
    for i, role in enumerate(["Send", "Here"]):
        v = [p[i] for p in pairs]
        print(" ", role, "observed workers", sorted(Counter(map(workers, v)).items()),
              "median CPU/wall", round(median(r["cpu"]/r["wall"] for r in v), 3),
              "max sampled runq ms", round(1000*max(r["runq_s"] for r in v), 3))
    print("  first", "".join(place))
    for field, vector in (("ms", delta), ("CPU ratio", cpu), ("concurrency ratio", occupancy)):
        print(" ", field, *(round(x, 3) for x in vector))
    for order in ("S", "H"):
        part = [v for v, role in zip(wall, place) if role == order]
        if part:
            print(" ", order, "first", len(part), "paired wall", round(gm(part), 4))


print("T n paired GM wall, CPU (Send / Here), CPU per wall (Here / Send), counts >1")
unpinned = []
for t in [1, 2, 4, 8, 10, 12, 16, 20]:
    group = []
    for i in range(10):
        subset = [r for r in rows if (r["threads"], r["round"]) == (t, i)]
        a, = (r for r in subset if r["arm"].startswith("mibz2@"))
        b, = (r for r in subset if r["arm"] == "mibz2")
        group.append((a,b))
    print(t, end=" ")
    compare(group, t in (8,10))
    if t > 10:
        unpinned.extend(group)
if all(workers(r)==8 and r["cpus"]=="all" for pair in unpinned for r in pair):
    print("12-20 same observed width", end=" ")
    compare(unpinned, True)
else:
    print("Not pooling 12-20")

# Exploratory, selected after reading the child timings. No rows are dropped.
print("T arm round wall_ms CPU_ms sampled_scan_ticks spinner_cpu sibling_in_decoder_set")
for x in rows:
    t = x["threads"]
    if t not in (8,10) or x["arm"] == "lbzip2":
        continue
    sample = [p.split("=")[1] for p in x["thread_cpu"].split() if p.startswith("mibz2-scan=")]
    ticks = round(100*float(sample[0])) if len(sample)==1 else "?"
    role = "Here" if x["arm"] == "mibz2" else "Send"
    hold = x["held_spinner"]
    print(t, role, x["round"], round(1000*x["wall"],1), round(1000*x["cpu"],1),
          ticks, hold["cpu"], hold["overlap"])
