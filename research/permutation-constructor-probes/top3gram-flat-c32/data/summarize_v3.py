"""Replay per-repeat v3 TSVs: medians of per-repeat values, v3/v2 ratios, overlap."""
import csv, statistics, sys
for path in sys.argv[1:]:
    rows = list(csv.DictReader(open(path), delimiter="\t"))
    cells = {}
    for r in rows:
        cells.setdefault((r["suite"], r["regime"]), {}).setdefault(r["arm"], []).append(r)
    for (suite, regime), arms in cells.items():
        def med(arm, k):
            return statistics.median(float(x[k]) for x in arms[arm])
        def rng(arm, k):
            v = [float(x[k]) for x in arms[arm]]
            return min(v), max(v)
        if "v3_level_bwt" not in arms:
            continue
        out = [path, suite, regime]
        for k in ["prop_ms", "C_ms", "CE_ms"]:
            r = med("v3_level_bwt", k) / med("v2_back_trie_mlp4", k)
            out.append(f"{k} v2={med('v2_back_trie_mlp4', k):.2f} v3={med('v3_level_bwt', k):.2f} ratio={r:.4f}")
        lo3, hi3 = rng("v3_level_bwt", "C_ms"); lo2, hi2 = rng("v2_back_trie_mlp4", "C_ms")
        out.append(f"C v3[{lo3:.2f}..{hi3:.2f}] v2[{lo2:.2f}..{hi2:.2f}] zero_overlap_v3_faster={hi3 < lo2}")
        c4 = med("ctrl_open_fwd_4lane", "CE_ms")
        out.append(f"CE/ctrl4 v3={med('v3_level_bwt','CE_ms')/c4:.4f} v2={med('v2_back_trie_mlp4','CE_ms')/c4:.4f}")
        print(" | ".join(out))
