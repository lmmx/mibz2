# 10t_par_fused i9 A/B + stage counters (investigation decoder-composition--par-fused-10t,
# cost planner rank 1 #3759): paired A/B against master (7d1b5da3) comparing 10t_stream,
# 10t_direct, 10t_inmem vs 10t_par_fused and 10t_par_fused_inmem on Wikidata x4 (10T unpinned,
# default and jcc32 builds), plus per-stage hardware counters and plan.py comparison; ~7 min
# (expect=25m).
#   just submit bench-par-fused-i9
bench-par-fused-i9:
    bash research/composition-probes/par-fused-10t/run.sh

validate-bench-par-fused-i9:
    python3 research/composition-probes/par-fused-10t/validate.py

# Post-MTF dispatcher, a six-arm cooperative comparison of the same recycled worker.
validate-bench-post-mtf-dispatch-i9:
    python3 -B research/composition-probes/post-mtf-dispatch/i9/validate.py
