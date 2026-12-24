"""Aggregate pq.py JSON lines into the R7 tables (stdout)."""
import json
import sys

rows = [json.loads(l) for f in sys.argv[1:] for l in open(f)]
hdr = ("id m init_nodes open_steps dSS d2 ss_dup gap_dup costmap_ok scale2_same T0_intact/pairs heur_intact/pairs "
       "interrupted singletons violated/cons ref_nodes ref_steps ref/open ref_bands open_bands ref_exact "
       "sgl_nodes sgl_steps sgl/open sgl_exact half_div")
print("\t".join(hdr.split()))
tot = {}
for d in rows:
    o, h, r, s = d["open"], d["heur"], d["heur"]["refined"], d["heur"]["refined_singletons_only"]
    vals = dict(id=d["id"], m=d["m"], init_nodes=d["init_nodes"], open_steps=o["steps"], dSS=o["dSS"], d2=o["d2"],
                ss_dup=o["ss_dup"], gap_dup=o["gap_dup"], costmap_ok=o["costmap_ok"],
                scale2_same=d["scale2"]["trace_identical"] and d["scale2"]["final_widths_doubled"],
                T0=f'{d["T0"]["intact"]}/{d["T0"]["pairs"]}', heur=f'{h["intact"]}/{h["pairs"]}',
                interrupted=h["interrupted"], singletons=h["singletons"], viol=f'{h["violated"]}/{h["constraints"]}',
                ref_nodes=r["nodes"], ref_steps=r["steps"], rr=round(r["steps"] / o["steps"], 3),
                ref_bands=r["bands"], open_bands=o["bands"], ref_exact=h["refined_map_equal_open"],
                sgl_nodes=s["nodes"], sgl_steps=s["steps"], sr=round(s["steps"] / o["steps"], 3),
                sgl_exact=s["map_equal_open"], half_div=d["half"]["first_divergence"])
    print("\t".join(str(v) for v in vals.values()))
    for k in ("m", "init_nodes"):
        tot[k] = tot.get(k, 0) + d[k]
    for k in ("steps", "dSS", "d2", "ss_dup", "gap_dup", "ss_new", "gap_new", "bands", "final_nodes", "near",
              "bot_wins", "top_wins", "equal", "mult_dups", "mult_dups_from_mult2", "mult_dups_from_mult_ge3",
              "mult_pairable", "mult_junctions_mult_ge3"):
        tot["open_" + k] = tot.get("open_" + k, 0) + o[k]
    for k in ("intact", "pairs", "interrupted", "singletons", "violated", "constraints", "cells", "cells_ge2"):
        tot["heur_" + k] = tot.get("heur_" + k, 0) + h[k]
        if k in ("intact", "pairs", "interrupted", "singletons", "cells"):
            tot["T0_" + k] = tot.get("T0_" + k, 0) + d["T0"][k]
    for k in ("nodes", "pair_runs", "exc_runs", "steps", "ss_new", "ss_dup", "gap_new", "gap_dup", "final_nodes",
              "bands", "near", "mult_dups_from_mult2"):
        tot["ref_" + k] = tot.get("ref_" + k, 0) + r[k]
    for k in ("nodes", "steps", "final_nodes", "bands", "ss_dup", "gap_dup"):
        tot["sgl_" + k] = tot.get("sgl_" + k, 0) + s[k]
    for k in ("odd_width", "odd_translation", "rows_in_odd_translation", "M", "strips_odd_width",
              "strips_odd_translation"):
        tot["par_" + k] = tot.get("par_" + k, 0) + d["parity"][k]
    tot["strips"] = tot.get("strips", 0) + d["strips"]
    tot["half_steps"] = tot.get("half_steps", 0) + d["half"]["steps"]
tot["all_costmap_ok"] = all(d["open"]["costmap_ok"] for d in rows)
tot["all_scale2_identical"] = all(d["scale2"]["trace_identical"] and d["scale2"]["final_widths_doubled"] for d in rows)
tot["all_refined_exact"] = all(d["heur"]["refined_map_equal_open"] and d["heur"]["refined_singletons_only"]["map_equal_open"]
                               for d in rows)
tot["all_refined_positions_superset"] = all(d["heur"]["refined_positions_superset"] and
                                            d["heur"]["refined_singletons_only"]["positions_superset"] for d in rows)
tot["all_half_inexact"] = all(not d["half"]["trace_identical"] for d in rows)
tot["ratios"] = dict(open_steps_over_dSS=round(tot["open_steps"] / tot["open_dSS"], 4),
                     open_steps_over_d2=round(tot["open_steps"] / tot["open_d2"], 4),
                     dSS_over_d2=round(tot["open_dSS"] / tot["open_d2"], 4),
                     ref_steps_over_open=round(tot["ref_steps"] / tot["open_steps"], 4),
                     sgl_steps_over_open=round(tot["sgl_steps"] / tot["open_steps"], 4),
                     ref_nodes_over_init=round(tot["ref_nodes"] / tot["init_nodes"], 4),
                     open_steps_per_init_node=round(tot["open_steps"] / tot["init_nodes"], 4),
                     ref_steps_per_node=round(tot["ref_steps"] / tot["ref_nodes"], 4),
                     heur_interrupted_over_pairs=round(tot["heur_interrupted"] / tot["heur_pairs"], 4),
                     T0_interrupted_over_pairs=round(tot["T0_interrupted"] / tot["T0_pairs"], 4),
                     ref_bands_over_open=round(tot["ref_bands"] / tot["open_bands"], 4),
                     odd_translation_share=round(tot["par_odd_translation"] / tot["init_nodes"], 4),
                     odd_width_share=round(tot["par_odd_width"] / tot["init_nodes"], 4),
                     dups_mult2_share=round(tot["open_mult_dups_from_mult2"] / tot["open_mult_dups"], 4),
                     pairable_share_of_dups=round(tot["open_mult_pairable"] / tot["open_mult_dups"], 4),
                     gap_new_share_of_steps=round(tot["open_gap_new"] / tot["open_steps"], 4),
                     dups_share_of_steps=round(tot["open_mult_dups"] / tot["open_steps"], 4))
print(json.dumps(tot, indent=1))
