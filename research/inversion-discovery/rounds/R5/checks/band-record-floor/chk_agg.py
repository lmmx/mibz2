"""Pool chk_brf.py output and compare with the inventor's agg8.txt ratios.
usage: python3 chk_agg.py fresh8.jsonl [inventor counts8.jsonl]"""
import json
import sys

FLAGS = ("open_ok", "law_eq_open", "word_first_ok", "word_last_ok", "inside_ok", "band_in_one_seg", "literal_law",
         "literal_is_whole_segment", "tour_len_ok")


def pool(path):
    rows = [json.loads(l) for l in open(path)]
    S = {}
    for r in rows:
        for k, v in r.items():
            if isinstance(v, bool) or k in ("block", "check", "secs", "p", "bits"):
                continue
            if isinstance(v, (int, float)):
                S[k] = S.get(k, 0) + v
            elif isinstance(v, list) and all(isinstance(x, (int, float)) for x in v):
                S[k] = [a + b for a, b in zip(S.get(k, [0] * len(v)), v)]
    return rows, S


rows, S = pool(sys.argv[1])
print("blocks", [r["block"] for r in rows])
for f in FLAGS:
    print(f"  {f:28s} {all(r[f] for r in rows)}")
print("  mixed segments", S["mixed"])
nb, nl, m = S["bands"], S["short"] + S["long"], S["m"]
R = {}
R["maximal/bands"] = S["maximal"] / nb
R["internal/bands"] = S["internal"] / nb
R["internal_literal/internal"] = S["internal_literal"] / S["internal"]
R["internal_cross_comp/internal"] = S["internal_cross_comp"] / S["internal"]
R["tau/maximal"] = S["tau"] / S["maximal"]
R["tau_resolve_rows/m"] = S["tau_resolve_rows"] / m
R["components/bands"] = S["components"] / nb
R["comp_pieces/maximal"] = S["comp_pieces"] / S["maximal"]
R["comp_resolve_rows/m"] = S["comp_resolve_rows"] / m
R["tour_cross/m"] = S["tour_cross_sealed_in_maximal"] / m
R["literal/bands"] = S["literal"] / nb
R["segments/bands"] = S["segments"] / nb
R["nonliteral_segments/nl"] = S["nonliteral_segments"] / nl
R["nl_word_bytes/nl"] = S["nl_word_bytes"] / nl
for nm in ("ideal", "seg", "seedX64", "seedX256"):
    G = S[f"{nm}_G"]
    R[f"{nm}: G/nl"] = G / nl
    R[f"{nm}: terminal group-steps/nl"] = S[f"{nm}_tgs"] / nl
    R[f"{nm}: q"] = S[f"{nm}_tgs"] / G
    R[f"{nm}: waste (busy/useful-1)"] = S[f"{nm}_busy"] / S["nl_word_bytes"] - 1
    R[f"{nm}: idle frac"] = 1 - S[f"{nm}_busy"] / (G * 8)
    R[f"{nm}: c>=2 / nl"] = S[f"{nm}_ge2"] / nl
    R[f"{nm}: c>=3 / nl"] = S[f"{nm}_ge3"] / nl
    R[f"{nm}: bayes h0/nl"] = S[f"{nm}_bayes_h0"] / nl
    R[f"{nm}: bayes h8/nl"] = S[f"{nm}_bayes_h8"] / nl
    R[f"{nm}: bayes h16/nl"] = S[f"{nm}_bayes_h16"] / nl
    R[f"{nm}: mispredicts/nl (h0 guard + c>=2)"] = (S[f"{nm}_bayes_h0"] + S[f"{nm}_ge2"]) / nl
    R[f"{nm}: mispredicts/nl (h8 guard + c>=2)"] = (S[f"{nm}_bayes_h8"] + S[f"{nm}_ge2"]) / nl
    R[f"{nm}: mispredicts/nl (h0 guard + c>=2 + c>=3)"] = (S[f"{nm}_bayes_h0"] + S[f"{nm}_ge2"] + S[f"{nm}_ge3"]) / nl
    R[f"{nm}: c hist 0/1/2/3/4+"] = S[f"{nm}_c_hist_0_1_2_3_4p"]
print("pooled totals: bands", nb, "literal", S["literal"], "short", S["short"], "long", S["long"], "m", m,
      "maximal", S["maximal"], "internal", S["internal"], "segments", S["segments"], "nl segments", S["nonliteral_segments"])
for k, v in R.items():
    print(f"  {k:48s} {v if isinstance(v, list) else round(v, 4)}")

if len(sys.argv) > 2:
    _, I = pool(sys.argv[2])
    inl = I["short"] + I["long"]
    print("\ninventor's 8 blocks (counts8.jsonl), same ratios where defined:")
    cmp = {"maximal/bands": I["maximal"] / I["bands"], "internal/bands": I["internal"] / I["bands"],
           "internal_literal/internal": I["internal_literal"] / I["internal"],
           "internal_cross_comp/internal": I["internal_cross_component"] / I["internal"],
           "tau/maximal": I["tau_pieces"] / I["maximal"], "tau_resolve_rows/m": I["tau_resolve_rows"] / I["m"],
           "components/bands": I["components"] / I["bands"], "comp_pieces/maximal": I["comp_mb_pieces"] / I["maximal"],
           "comp_resolve_rows/m": I["comp_resolve_rows"] / I["m"], "tour_cross/m": I["tour_cross_sealed_in_maximal"] / I["m"],
           "literal/bands": I["literal"] / I["bands"], "nonliteral_segments/nl": I["nonliteral_segments"] / inl,
           "nl_word_bytes/nl": I["p8_lane_steps"] / inl,
           "ideal: G/nl": I["p8_group_steps"] / inl, "ideal: terminal group-steps/nl": I["p8_terminal_groupsteps"] / inl,
           "ideal: q": I["p8_terminal_groupsteps"] / I["p8_group_steps"],
           "ideal: mispredicts/nl (h8 guard + c>=2)": (I["p8_any_bayes_err_h8"] + sum(I["p8_c_hist_0_1_2_3_4plus"][2:])) / inl,
           "seg: G/nl": I["p8_seg_group_steps"] / inl, "seg: terminal group-steps/nl": I["p8_seg_terminal_groupsteps"] / inl,
           "seg: q": I["p8_seg_terminal_groupsteps"] / I["p8_seg_group_steps"],
           "seg: mispredicts/nl (h0 guard + c>=2)": (I["p8_seg_any_bayes_err_h0"] + sum(I["p8_seg_c_hist_0_1_2_3_4plus"][2:])) / inl}
    for k, v in cmp.items():
        print(f"  {k:48s} inventor {v:.4f}   check {R[k]:.4f}   ratio {R[k] / v if v else float('nan'):.3f}")
