"""Replay per-repeat v4 TSVs: medians, v4/v2 ratios, zero-overlap checks, and CE/ctrl4."""
import csv
import statistics
import sys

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

        c4_ce = med("ctrl_open_fwd_4lane", "CE_ms")
        c4_lo, c4_hi = rng("ctrl_open_fwd_4lane", "CE_ms")
        spread = c4_hi / c4_lo
        valid = "VALID" if spread <= 1.25 else "VOID"
        print(f"=== {path} | {suite} [{regime}] | ctrl4 spread={spread:.4f} ({valid}) ===")
        v2_c = med("v2_back_trie_mlp4", "C_ms")
        v2_lo, v2_hi = rng("v2_back_trie_mlp4", "C_ms")
        c4_c = med("ctrl_open_fwd_4lane", "C_ms")
        for arm in arms:
            c_m = med(arm, "C_ms")
            c_lo, c_hi = rng(arm, "C_ms")
            e_m = med(arm, "E_ms")
            ce_m = med(arm, "CE_ms")
            d_m = med(arm, "discover_ms")
            t_m = med(arm, "table_ms")
            p_m = med(arm, "prop_ms")
            zo = (c_hi < v2_lo) if arm.startswith("v4") else False
            print(
                f"  {arm:<22} C={c_m:7.2f} [{c_lo:6.2f}..{c_hi:6.2f}] (C/v2={c_m/v2_c:.4f}, C/c4={c_m/c4_c:.4f}, zo_v2={zo}) "
                f"E={e_m:6.2f} CE={ce_m:7.2f} (CE/c4={ce_m/c4_ce:.4f}) | disc={d_m:6.2f} tbl={t_m:6.2f} prop={p_m:6.2f}"
            )
