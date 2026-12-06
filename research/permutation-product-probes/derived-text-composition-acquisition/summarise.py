"""Apply the frozen decision rules (registration.md) to data/heldout_levels.tsv."""
import csv
import sys
from collections import defaultdict

path = sys.argv[1] if len(sys.argv) > 1 else "data/heldout_levels.tsv"
rows = list(csv.DictReader(open(path), delimiter="\t"))

# E0
d3 = {r["block"]: r for r in rows if r["depth"] == "3" and r["strategy"] == "direct" and r["method"] == "Sub"}
print("E0 blocks", len(d3))
print("E0 sum n", sum(int(r["n"]) for r in d3.values()), "(expect 104398845)")
print("E0 sum r(L)", sum(int(r["r_L"]) for r in d3.values()), "(expect 7508693)")
print("E0 sum k(u3)", sum(int(r["k"]) for r in d3.values()), "(expect 2831933)")
print("E0 sum r_D(u3)", sum(int(r["r_D"]) for r in d3.values()), "(expect 741399)")
n_tot = sum(int(r["n"]) for r in d3.values())

tot = defaultdict(int)
first = defaultdict(int)
per_block = defaultdict(dict)
levels = defaultdict(list)
for r in rows:
    key = (int(r["depth"]), r["strategy"], r["policy"], r["method"])
    s = int(r["steps"])
    tot[key] += s
    ls = [int(x) for x in r["level_steps"].split(",")]
    first[key] += ls[0]
    per_block[key][r["block"]] = s
    levels[key].append(ls)

print()
print("depth strategy policy method  steps  /n  ratio_vs_direct_best  first_level_share")
for d in (3, 4, 6, 8):
    db = tot[(d, "direct", "Raw", "Best")]
    print(f"-- depth {d}: k = {sum(int(r['k']) for r in rows if r['depth']==str(d) and r['strategy']=='direct' and r['method']=='Sub')}"
          f"; direct Sub {tot[(d,'direct','Raw','Sub')]:,} Hop {tot[(d,'direct','Raw','Hop')]:,} Best {db:,}")
    for key in sorted(k for k in tot if k[0] == d):
        _, s, p, m = key
        print(f"   {s:7s} {p:5s} {m:4s} {tot[key]:>12,} {tot[key]/n_tot:7.4f}n  {tot[key]/db:7.4f}x  {first[key]/tot[key]:6.3f}")

print()
print("D1/D3: best valid (Raw|Word) chain vs direct Best, and first-level bound")
for d in (3, 4, 6, 8):
    db = tot[(d, "direct", "Raw", "Best")]
    valid = {k: v for k, v in tot.items() if k[0] == d and k[1] != "direct" and k[2] in ("Raw", "Word")}
    bk = min(valid, key=valid.get)
    blocks_below = sum(1 for b, s in per_block[bk].items() if s < per_block[(d, "direct", "Raw", "Best")][b])
    # Lower bound for any chain through u[0]: min first level (Sub vs Hop) of letter strategy.
    lb = min(first[(d, "letter", "Raw", "Sub")], first[(d, "letter", "Raw", "Hop")])
    lb2 = min(first[(d, "bigram", "Raw", "Sub")], first[(d, "bigram", "Raw", "Hop")])
    print(f"  d={d}: best {bk[1:]} {valid[bk]:,} = {valid[bk]/db:.4f}x direct ({blocks_below}/116 blocks below);"
          f" first-level floor via u[0] {lb/db:.4f}x, via u[..2] {lb2/db:.4f}x;"
          f" verdict {'PASS' if valid[bk] <= 0.5*db else 'STOP' if d == 3 else 'no opportunity'}")

print()
print("D2: chain/Word/Best per-level steps strictly decreasing from level 1")
for d in (3, 4, 6, 8):
    ls = levels[(d, "chain", "Word", "Best")]
    dec = sum(1 for v in ls if all(v[i] > v[i + 1] for i in range(len(v) - 1)))
    nlev = defaultdict(int)
    for v in ls:
        nlev[len(v)] += 1
    # level-by-level totals
    width = max(len(v) for v in ls)
    sums = [sum(v[i] for v in ls if len(v) > i) for i in range(width)]
    print(f"  d={d}: {dec}/116 decreasing ({dec/116:.1%}); level counts {dict(nlev)}; level totals {sums}")

print()
print("Word merging between levels: bands entering level 2, Raw vs Word vs Route (Sub)")
for d in (3, 4, 6, 8):
    for s in ("letter", "bigram", "chain"):
        out = []
        for p in ("Raw", "Word", "Route"):
            t = sum(int(r["level_bands_in"].split(",")[1]) for r in rows
                    if r["depth"] == str(d) and r["strategy"] == s and r["policy"] == p and r["method"] == "Sub"
                    and len(r["level_bands_in"].split(",")) > 1)
            out.append(t)
        print(f"  d={d} {s:6s}: raw {out[0]:,} word {out[1]:,} route {out[2]:,}")

print()
print("Eliminated-band floor (E_sub, each elimination >= 1 step)")
for d in (3, 8):
    for s in ("direct", "letter", "chain"):
        key = (d, s, "Word" if s != "direct" else "Raw", "Sub")
        el = sum(sum(int(x) for x in r["level_elims"].split(",")) for r in rows
                 if (int(r["depth"]), r["strategy"], r["policy"], r["method"]) == key)
        print(f"  d={d} {s:6s}: elims {el:,} ({el/n_tot:.4f}n), steps {tot[key]:,}, steps/elim {tot[key]/el:.3f}")

print()
print("Universal floor F(T) = L-run pieces outside the target (any word-valid chain, any order, E_sub)")
for d in (3, 4, 6, 8):
    fl = {r["block"]: int(r["floor_F"]) for r in rows if r["depth"] == str(d)}
    F = sum(fl.values())
    db = tot[(d, "direct", "Raw", "Best")]
    valid = {k: v for k, v in tot.items() if k[0] == d and k[1] != "direct" and k[2] in ("Raw", "Word")}
    bk = min(valid, key=valid.get)
    print(f"  d={d}: F = {F:,} ({F/n_tot:.4f}n, {F/7508693:.4f} r(L)) = {F/db:.4f}x direct E_sub;"
          f" best valid chain {valid[bk]/F:.3f}x F; direct {db/F:.3f}x F; v4d (11,996,922) = {11996922/F:.3f}x F" if d == 3 else
          f"  d={d}: F = {F:,} ({F/n_tot:.4f}n) = {F/db:.4f}x direct E_sub; best valid chain {valid[bk]/F:.3f}x F")
