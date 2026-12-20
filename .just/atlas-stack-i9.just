# Combined atlas-stack i9 A/B + breadth guardrails + perf stat on 10t_par_fused
# (investigation explore--atlas-hill-climb-2026-12-20, PR #3814): measures pf_base,
# pf_base_atlas, pf_wk, pf_wk_i1b, pf_wk_d1d9, pf_wk_d5, pf_wk_h2, and pf_wk_atlas across
# 10t_par_fused (Wikidata x4, 10T unpinned), 10t_par_fused_inmem, 5-corpus breadth guardrails
# (text, runs, pattern, records, random), text_1t, and 1t_oneshot in default and jcc32 builds;
# ~7-10 min single-shot (expect=20m, fits <900 s).
#   just submit bench-atlas-stack-i9
bench-atlas-stack-i9:
    bash research/explorations/atlas-hill-climb-2026-12-20/i9/run.sh

validate-bench-atlas-stack-i9:
    python3 research/explorations/atlas-hill-climb-2026-12-20/i9/validate.py
