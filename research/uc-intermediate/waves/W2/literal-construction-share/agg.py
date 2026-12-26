"""Pool lit_replay.py outputs; per-block means and shares. usage: python3 agg.py out/lit-x1-train.jsonl"""
import json, sys
rows = [json.loads(l) for l in open(sys.argv[1])]
nb = len(rows)
keys = [k for k in rows[0] if isinstance(rows[0][k], (int, float)) and not isinstance(rows[0][k], bool) and k not in ("id", "sec")]
tot = {k: sum(r[k] for r in rows) for k in keys}
print(f"blocks {nb}; exact {sum(1 for r in rows if r.get('exact'))}/{nb}")
for k in keys:
    print(f"{k:22s} {tot[k]:14,d}  {tot[k]/nb:12,.1f}/blk")
def sh(a, b): return f"{tot[a]/tot[b]:.4f}"
print()
print("lit_steps / steps", sh("lit_steps", "steps"), "; lit eq/bot/top share of lit steps",
      round(tot["lit_eq"]/tot["lit_steps"],4), round(tot["lit_bot"]/tot["lit_steps"],4), round(tot["lit_top"]/tot["lit_steps"],4))
print("lit_rows / m", sh("lit_rows", "m"))
print("c_N0 / N0", sh("c_N0", "N0"), "; gap nodes removed", tot["N0"] - tot["c_N0"], f"= {(tot['N0']-tot['c_N0'])/nb:.1f}/blk")
print("dgaps vanish", sh("dgaps_all_lit", "dgaps"), "; igaps vanish", sh("igaps_all_lit", "igaps"))
print("lit_bands_open / bands", sh("lit_bands_open", "bands"), "; lit_bands_max / lit_bands_open", sh("lit_bands_max", "lit_bands_open"))
print("premerged_bands / bands", sh("premerged_bands", "bands"), "; removed bands", tot["bands"]-tot["premerged_bands"], f"= {(tot['bands']-tot['premerged_bands'])/nb:.1f}/blk")
print("c_Nf / Nf", sh("c_Nf", "Nf"), "; merge advances / strips", sh("merge_advances", "ns"), "; isects / merge advances", sh("isects", "merge_advances"))
print("c_steps / steps", sh("c_steps", "steps"), "; half steps share", sh("half_steps", "steps"), "; joins share", sh("joins", "steps"))
