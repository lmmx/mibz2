"""Exploratory (not a frozen rule): anatomy of switched rounds from trace.csv. For each switched run, the gaps
(pair rounds between switches), the band change d_{t+1}/d_t and removed fraction at a switched round, mu_{t+1}
right after it, and where the neutral run's mu_t first falls below mu*. usage: python3 switch_anatomy.py DATA_DIR"""
import csv, statistics, sys
from collections import defaultdict

runs = defaultdict(list)
for r in csv.DictReader(open(f"{sys.argv[1]}/trace.csv")):
    if r["seed"] != "1": continue
    runs[(r["window"], int(r["index"]), float(r["mustar"]))].append(r)
def med(xs): return statistics.median(xs) if xs else float("nan")
print("seed 1, all blocks")
first = defaultdict(list); tail = []
for (w, i, ms), tr in runs.items():
    if ms != 0.0: continue
    mus = [float(x["mu"]) for x in tr if x["kind"] != "B"]
    for t in (0.05, 0.1, 0.25):
        first[t].append(next((k for k, u in enumerate(mus) if u < t), len(mus)))
    # fraction of neutral rounds spent after mu first falls below 0.1, and rows still live then
    k = next((k for k, u in enumerate(mus) if u < 0.1), None)
    if k is not None: tail.append((len(mus) - k) / len(mus))
for t in (0.05, 0.1, 0.25):
    print(f"neutral: first pair round with mu_t < {t}: median {med(first[t])}, min {min(first[t])}, max {max(first[t])}")
print(f"neutral: share of pair rounds after mu_t first < 0.1: median {med(tail):.3f}, min {min(tail):.3f}")
for ms in (0.05, 0.1, 0.25):
    gaps = []; jump = []; after = []; frac = []; nsw = []
    for (w, i, m), tr in runs.items():
        if m != ms: continue
        last = -1; k = 0; c = 0
        for j, x in enumerate(tr):
            if x["kind"] == "B": continue
            if x["kind"] == "S":
                c += 1; gaps.append(k - last - 1); last = k
                frac.append(int(x["removed"]) / int(x["m"]))
                if j + 1 < len(tr):
                    jump.append(int(tr[j + 1]["d"]) / int(x["d"]))
                    if tr[j + 1]["kind"] != "B": after.append(float(tr[j + 1]["mu"]))
            k += 1
        nsw.append(c)
    print(f"mu*={ms}: switched rounds per block median {med(nsw)} (min {min(nsw)}, max {max(nsw)}); "
          f"gap before a switch median {med(gaps)}; removed fraction at a switch median {med(frac):.3f}; "
          f"d_(t+1)/d_t at a switch median {med(jump):.3f} (max {max(jump):.3f}); mu right after median {med(after):.3f} (min {min(after):.3f})")
