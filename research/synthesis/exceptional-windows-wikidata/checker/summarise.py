"""Summarise checker output (README §5-§6): checks the block set against strata/wikidata_strata.csv, then prints
per-threshold aggregates and the frozen verdicts. usage: python3 summarise.py STRATA_CSV DATA_DIR"""
import csv, statistics, sys

def ranks(xs):
    order = sorted(range(len(xs)), key=lambda i: xs[i]); r = [0.0] * len(xs); i = 0
    while i < len(xs):
        j = i
        while j + 1 < len(xs) and xs[order[j + 1]] == xs[order[i]]: j += 1
        for k in range(i, j + 1): r[order[k]] = (i + j) / 2
        i = j + 1
    return r
def spearman(a, b):
    ra, rb = ranks(a), ranks(b); ma, mb = statistics.mean(ra), statistics.mean(rb)
    num = sum((x - ma) * (y - mb) for x, y in zip(ra, rb))
    den = (sum((x - ma) ** 2 for x in ra) * sum((y - mb) ** 2 for y in rb)) ** 0.5
    return num / den if den else float("nan")
def q(xs, p): xs = sorted(xs); return xs[min(len(xs) - 1, int(p * (len(xs) - 1) + 0.5))]

strata_csv, data = sys.argv[1:3]
strata = {(row["window"].split("/")[-1], int(row["block"])): (int(row["n"]), int(row["r"])) for row in csv.DictReader(open(strata_csv))}
rows = list(csv.DictReader(open(f"{data}/summary.csv")))
mine = {(r["window"], int(r["block"])): (int(r["n"]), int(r["r"])) for r in rows}
assert mine == strata, "block set or (n, r) differs from wikidata_strata.csv: run void"
assert not any(int(r["capped"]) for r in rows)
print(f"blocks: {len(mine)} (match wikidata_strata.csv in n and r)")

by = {}
for r in rows: by.setdefault((int(r["seed"]), float(r["mustar"])), []).append(r)
seeds = sorted({s for s, _ in by}); MS = (0.0, 0.05, 0.1, 0.25)
f = lambda rs, k: [float(r[k]) for r in rs]

for seed in seeds:
    neu = by[(seed, 0.0)]
    print(f"\n## seed {seed}" + (" (primary)" if seed == 1 else " (sensitivity)"))
    print("neutral run, smallest C with D(mu*, C) (= #pair rounds with mu_t < mu*):")
    for key, ms in (("C005", 0.05), ("C010", 0.1), ("C025", 0.25)):
        C = f(neu, key); R = f(neu, "R")
        print(f"  mu*={ms}: min {min(C):.0f}, median {statistics.median(C):.0f}, p90 {q(C, .9):.0f}, max {max(C):.0f}; "
              f"C/R median {statistics.median([c / x for c, x in zip(C, R)]):.3f}; "
              f"Spearman(C, r) {spearman(C, f(neu, 'r')):+.3f}, Spearman(C, R) {spearman(C, R):+.3f}")
    print(f"  neutral mu_t: min over blocks {min(f(neu, 'min_mu')):.6f}; median of block medians {statistics.median(f(neu, 'median_mu')):.6f}; "
          f"fallbacks total {sum(f(neu, 'fallbacks')):.0f}")
    print("| mu* | R total | R median (min-max) | switched median (max) | max d/d0 (worst block) | sum d/d0 median | productions / (r2-1) | productions / 1.279r | fallbacks |")
    print("|---|---|---|---|---|---|---|---|---|")
    base = None
    for ms in MS:
        rs = by[(seed, ms)]; R = f(rs, "R"); pr = f(rs, "productions")
        fl = sum(f(rs, "floor_r2m1")); rr = sum(f(rs, "r"))
        line = (f"| {ms} | {sum(R):.0f} | {statistics.median(R):.0f} ({min(R):.0f}-{max(R):.0f}) | {statistics.median(f(rs, 'switched')):.0f} ({max(f(rs, 'switched')):.0f}) | "
                f"{max(f(rs, 'max_d_over_d0')):.3f} | {statistics.median(f(rs, 'sum_d_over_d0')):.2f} | {sum(pr) / fl:.4f} | {sum(pr) / (1.279 * rr):.4f} | {sum(f(rs, 'fallbacks')):.0f} |")
        print(line)
        if ms == 0.0: base = (sum(R), sum(pr))
    # frozen verdicts
    C10 = f(neu, "C010")
    print(f"verdict C (mu*=0.1): {'C BOUNDED' if max(C10) <= 4 else 'C SPREAD'} (max C {max(C10):.0f})")
    for ms in MS[1:]:
        rs = by[(seed, ms)]; R = sum(f(rs, "R")); pr = sum(f(rs, "productions")); md = max(f(rs, "max_d_over_d0"))
        dR = R / base[0] - 1; dP = pr / base[1] - 1
        if abs(dR) < 0.10: v = "SWITCHING NEUTRAL"
        elif dR <= -0.10 and md <= 2 and dP <= 0.05: v = "SWITCHING PAYS"
        else: v = "SWITCHING COSTS"
        print(f"verdict switching mu*={ms}: {v} (rounds {dR:+.1%}, productions {dP:+.1%}, worst max d/d0 {md:.3f})")
