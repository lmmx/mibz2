"""Pool brf_counts.py output (JSON lines) over blocks and print totals and ratios.
usage: python3 brf_agg.py counts8.jsonl"""
import json
import sys

rows = [json.loads(l) for l in open(sys.argv[1])]
ids = [r["block"] for r in rows]
S = {}
for r in rows:
    for k, v in r.items():
        if isinstance(v, bool) or k in ("block", "check", "secs"):
            continue
        if isinstance(v, (int, float)):
            S[k] = S.get(k, 0) + v
        elif isinstance(v, list) and all(isinstance(x, (int, float)) for x in v):
            S[k] = [a + b for a, b in zip(S.get(k, [0] * len(v)), v)]
print("blocks", ids, "all checks ok:", all(r["check_ok"] for r in rows))
for k in sorted(S):
    if k.endswith("_q_any") or k == "band_width_mean":
        continue
    print(f"{k}\t{S[k]}")
b = S["bands"]; nl = S["short"] + S["long"]
print("--- ratios (pooled) ---")
def pr(name, x):
    print(f"{name}\t{x:.4f}")
pr("maximal/bands", S["maximal"] / b)
pr("internal/bands", S["internal"] / b)
pr("internal_literal/internal", S["internal_literal"] / S["internal"])
pr("internal_cross_component/internal", S["internal_cross_component"] / S["internal"])
pr("internal_literal_cross_component/internal", S["internal_literal_cross_component"] / S["internal"])
pr("literal_records_after_merge/literal", S["literal_records_after_merge"] / S["literal"])
pr("tau_pieces/bands", S["tau_pieces"] / b)
pr("tau_pieces/maximal", S["tau_pieces"] / S["maximal"])
pr("tau_resolve_rows/m", S["tau_resolve_rows"] / S["m"])
pr("components/bands", S["components"] / b)
pr("comp_mb_pieces/maximal", S["comp_mb_pieces"] / S["maximal"])
pr("comp_resolve_rows/m", S["comp_resolve_rows"] / S["m"])
pr("mb2_rows/m", S["mb2_rows"] / S["m"])
pr("tour_cross_sealed_in_maximal/m", S["tour_cross_sealed_in_maximal"] / S["m"])
pr("tour_same_sealed/m", S["tour_same_sealed"] / S["m"])
pr("tour_same_maximal/m", S["tour_same_maximal"] / S["m"])
pr("bucket_splits/bands", S["bucket_splits"] / b)
for o in ("I", "D"):
    pr(f"cls_{o}_transitions/bands", S[f"cls_{o}_transitions"] / b)
    for h in (0, 1, 2, 4, 8):
        pr(f"cls_{o}_bayes_err_h{h}/bands", S[f"cls_{o}_bayes_err_h{h}"] / b)
for nm in ("D_nl", "I_nl", "D_all"):
    n_ = S[f"w_{nm}_n"]
    pr(f"w_{nm}_same_as_prev/n", S[f"w_{nm}_same_as_prev"] / n_)
    pr(f"w_{nm}_bayes_err_h0/n", S[f"w_{nm}_bayes_err_h0"] / n_)
    pr(f"w_{nm}_bayes_err_h1/n", S[f"w_{nm}_bayes_err_h1"] / n_)
pr("p10_own_lookups/p8_lookups", S["p10_own_lookups"] / S["p8_lookups"])
pr("p10_own_nonliteral/nonliteral_bands", S["p10_own_nonliteral"] / nl)
pr("p10_own_nl_bayes_err_h1/nl", S["p10_own_nl_bayes_err_h1"] / nl)
pr("p10_own_nl_same_as_prev/nl", S["p10_own_nl_same_as_prev"] / nl)
for w in ("p8", "p10"):
    G = S[f"{w}_group_steps"]
    pr(f"{w}_lane_steps/nl", S[f"{w}_lane_steps"] / nl)
    pr(f"{w}_group_steps/nl", G / nl)
    pr(f"{w}_terminal_groupsteps/nl", S[f"{w}_terminal_groupsteps"] / nl)
    pr(f"{w}_q_any(pooled)", S[f"{w}_terminal_groupsteps"] / G)
    pr(f"{w}_idle/(G*8)", S[f"{w}_idle_lane_steps"] / (G * 8))
    h = S[f"{w}_c_hist_0_1_2_3_4plus"]
    pr(f"{w}_groupsteps_c>=3/nl", (h[3] + h[4]) / nl)
    pr(f"{w}_terminals_in_c>=3_beyond2/nl (upper: 3x h3 + 8x h4 - 2x)", (h[3] * 1 + h[4] * 6) / nl)
    for hh in (0, 1, 2, 4, 8, 12, 16):
        pr(f"{w}_any_bayes_err_h{hh}/nl", S[f"{w}_any_bayes_err_h{hh}"] / nl)
pr("chunks32_nonliteral/nl", S["chunks32_nonliteral"] / nl)
pr("long_word_bytes/long", S["long_word_bytes"] / S["long"])
pr("distinct_long_word_bytes/long_word_bytes", S["distinct_long_word_bytes"] / S["long_word_bytes"])
