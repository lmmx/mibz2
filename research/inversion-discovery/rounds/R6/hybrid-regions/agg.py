"""Aggregate census.py output (8 blocks) into per-class tables and x1 scale factors.
usage: agg.py census8.jsonl > agg.out   (also writes agg.json next to the input)"""
import json
import sys

CL = ["I", "N1", "N2", "T"]
X1 = dict(m=26567581, n=209697662, r=15141602, bands=827858, steps=2668970, strips=755021, lit_bands=458991,
          lit=21672913, records=16320934)
rows = [json.loads(l) for l in open(sys.argv[1])]
ids = [o["block"] for o in rows]


def tot(key):
    v = rows[0][key]
    if isinstance(v, list):
        if isinstance(v[0], list):
            return [[sum(o[key][a][b] for o in rows) for b in range(len(v[0]))] for a in range(len(v))]
        return [sum(o[key][a] for o in rows) for a in range(len(v))]
    return sum(o[key] for o in rows)


A = {k: tot(k) for k in rows[0] if k not in ("block", "open_diff", "skip", "secs")}
A["ids"] = ids
A["open_diff_all_empty"] = all(not o["open_diff"] for o in rows)
A["skip"] = {}
for name in rows[0]["skip"]:
    A["skip"][name] = {k: (sum(o["skip"][name][k] for o in rows) if not isinstance(rows[0]["skip"][name][k], list)
                           else [sum(o["skip"][name][k][a] for o in rows) for a in range(4)])
                       for k in rows[0]["skip"][name]}
m8, n8, r8 = A["m"], A["n"], A["r"]
bands8 = sum(sum(x) for x in A["bands_by_kind_class"])
lit_bands8 = sum(A["bands_by_kind_class"][0])
A["scale_m"] = X1["m"] / m8
A["scale_n"] = X1["n"] / n8
A["scale_r"] = X1["r"] / r8
A["scale_bands"] = X1["bands"] / bands8
A["scale_steps"] = X1["steps"] / A["steps"]
A["scale_lit_bands"] = X1["lit_bands"] / lit_bands8
print("blocks", ids, "open replay exact on all:", A["open_diff_all_empty"])
print(f"n {n8:,}  m {m8:,}  r {r8:,}  m/n {m8/n8:.4f} (x1 0.1267)  scale m {A['scale_m']:.3f} r {A['scale_r']:.3f} "
      f"bands {A['scale_bands']:.3f} steps {A['scale_steps']:.3f} lit_bands {A['scale_lit_bands']:.3f}")
print("\nper class (8 blocks):")
hdr = ["runs", "records", "rows", "visits", "lit", "inline", "long", "bytes", "long_bytes", "streak_visits", "w1_visits", "lit_rows_by_class"]
print("class " + " ".join(f"{h:>13s}" for h in hdr))
for c in range(4):
    print(f"{CL[c]:5s} " + " ".join(f"{A[h][c]:13,d}" for h in hdr))
print("total " + " ".join(f"{sum(A[h]):13,d}" for h in hdr))
st = A["streak_total"]
print(f"\nidentifier reference (literal visits in tour streaks >= 32): {st:,} = {st/m8:.4f} m (C233: 0.4316)")
iv = A["visits"][0]
print(f"I class: {iv:,} visits = {iv/m8:.4f} m; covers {A['streak_visits'][0]/st:.4f} of the reference; "
      f"false inclusions {1 - A['streak_visits'][0]/iv:.4f}; I literal share {A['lit'][0]/iv:.4f}; I w1 share {A['w1_visits'][0]/iv:.4f}")
print(f"I2 (I with both L-neighbour runs thin A_id): {A['I2_visits']:,} visits, covers {A['I2_streak']/st:.4f}, false {1-A['I2_streak']/A['I2_visits']:.4f}")
sv = A["seam_visits"]
print("\nseam matrix, consecutive VISITS (tour order, from row-class -> to row-class):")
print("      " + " ".join(f"{c:>10s}" for c in CL))
for a in range(4):
    print(f"{CL[a]:5s} " + " ".join(f"{sv[a][b]:10,d}" for b in range(4)))
cross = sum(sv[a][b] for a in range(3) for b in range(3) if a != b)
print(f"visit transitions between different thin classes: {cross:,} = {cross/m8:.4f} per visit; "
      f"I<->other: {sv[0][1]+sv[0][2]+sv[1][0]+sv[2][0]:,}")
sr = A["seam_rows"]
print("\nseam matrix, consecutive ROWS (text order):")
for a in range(4):
    print(f"{CL[a]:5s} " + " ".join(f"{sr[a][b]:10,d}" for b in range(4)))
print(f"row transitions thin<->thick: {sum(sr[a][3] + sr[3][a] for a in range(3)):,}; I<->T {sr[0][3]+sr[3][0]:,}")
bt = A["bands_by_kind_class"]
print("\nOpen sealed bands by kind x class of their rows (cols I N1 N2 T mixed):")
for k, nm in enumerate(("literal", "short", "long")):
    print(f"  {nm:8s} " + " ".join(f"{bt[k][c]:8,d}" for c in range(5)) + f"   total {sum(bt[k]):,}")
print(f"  bands {bands8:,}; mixed {sum(bt[k][4] for k in range(3)):,} ({sum(bt[k][4] for k in range(3))/bands8:.3f}); "
      f"class cuts strictly inside bands {A['band_cuts_inside']:,} (literal {A['band_cuts_inside_literal']:,})")
print(f"\nOpen replay: steps {A['steps']:,}; gap-gap steps {A['gg_steps']:,} = literal-only steps {A['lit_only_steps']:,} "
      f"= empty final nodes {A['final_empty']:,}; literal bands {lit_bands8:,} = overlay pieces {A['overlay_lit_pieces']:,}; "
      f"maximal literal pieces {A['max_lit_pieces']:,}")
print(f"  gg/steps {A['gg_steps']/A['steps']:.4f}; init nodes {A['init_nodes']:,} (gaps {A['gap_nodes']:,}); final nodes {A['final_nodes']:,}")
print(f"  R-blocks {A['R_blocks']:,}; J intervals {A['I_gaps_rows']:,}; literal rows {A['lit_rows']:,} (= literal visits {sum(A['lit']):,})")
print("\nskip-wiring K=2 W0=2 (literal-streaks definitions), candidate runs restricted to class subsets:")
for name, s in A["skip"].items():
    print(f"  {name:7s} dead {s['dead']:8,d} (by class {s['dead_by'][:3]}) j_rows {s['j_rows']:8,d} pre_runs {s['pre_runs']:7,d} "
          f"pre_rows {s['pre_rows']:8,d} cand_runs {s['cand_runs']:7,d} comp2 {s['comp2']:6,d}")
print("\nstrip exclusivity (non-literal band paths, band class = class of the band's rows; col 5 = mixed bands):")
print(f"  strips exclusive to one band class: {A['strips_exclusive_by_band_class']} ; crossed by >= 2 classes: {A['strips_multi']:,}; "
      f"uncrossed {A['strips_uncrossed']}")
tr = sum(A["strip_rows_exclusive"]) + A["strip_rows_multi"]
print(f"  strip rows exclusive {A['strip_rows_exclusive']} ; multi {A['strip_rows_multi']:,} ({A['strip_rows_multi']/tr:.4f} of strip rows)")
print(f"  forward-simulation steps by band class: {A['sim_steps_by_band_class']} (total {sum(A['sim_steps_by_band_class']):,})")
json.dump(A, open(sys.argv[1].replace(".jsonl", "") + "_agg.json", "w"), indent=1)
