"""Summarise time.sh output: per (route, build) the U/base ratio of warm wall (reps >= 1),
as the median of per-round ratios with a bootstrap 95% interval, plus minor faults and CPU ticks."""
import sys, re, random, statistics, collections
rows = collections.defaultdict(list)
for line in open(sys.argv[1]):
    d = dict(kv.split("=", 1) for kv in line.split() if "=" in kv)
    if int(d["rep"]) == 0:
        continue
    key = (d["mode"] + d["t"], d["build"])
    rows[(key, d["arm"], int(d["round"]))].append((float(d["ms"]), int(d["minflt"]), int(d["utick"]) + int(d["stick"])))
cells = sorted({k for (k, _, _) in rows})
random.seed(1)
print("route\tbuild\tbase_ms\tu_ms\tratio_u_over_base\tci95\tbase_minflt\tu_minflt\tbase_cpu_ticks\tu_cpu_ticks")
for k in cells:
    rounds = sorted({r for (kk, _, r) in rows if kk == k})
    ratios, bms, ums, bf, uf, bc, uc = [], [], [], [], [], [], []
    for r in rounds:
        b, u = rows[(k, "base", r)], rows[(k, "u", r)]
        mb, mu = statistics.median(x[0] for x in b), statistics.median(x[0] for x in u)
        ratios.append(mu / mb); bms.append(mb); ums.append(mu)
        bf += [x[1] for x in b]; uf += [x[1] for x in u]; bc += [x[2] for x in b]; uc += [x[2] for x in u]
    boots = sorted(statistics.median(random.choices(ratios, k=len(ratios))) for _ in range(2000))
    print(f"{k[0]}\t{k[1]}\t{statistics.median(bms):.1f}\t{statistics.median(ums):.1f}\t{statistics.median(ratios):.4f}\t[{boots[50]:.4f}, {boots[1949]:.4f}]\t{statistics.median(bf)}\t{statistics.median(uf)}\t{statistics.mean(bc):.1f}\t{statistics.mean(uc):.1f}")
