# Separate high-precision guardrail follow-up for S* = arm15_RBSM vs arm00_BASE
# (bench-factorial-sstar-confirm-i9's frozen HOLD remains untouched):
# runs_10t (file_mult=8, inner_reps=32) and pattern_10t (file_mult=8, inner_reps=4) across
# 30 paired AB/BA rounds in default and jcc32 builds, with #3820 asm_check parity and
# unmultiplexed Comet Lake perf stat (instructions + branch-misses alignment check) on both
# cells and both builds; ~2-3 min (expect=10m).
#   just submit bench-factorial-sstar-guardrail-followup-i9
bench-factorial-sstar-guardrail-followup-i9:
    bash research/composition-probes/factorial-stack-composition/guardrail_followup/run.sh

validate-bench-factorial-sstar-guardrail-followup-i9:
    python3 research/composition-probes/factorial-stack-composition/guardrail_followup/validate.py
