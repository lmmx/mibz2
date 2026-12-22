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

# Three-arm output-page provisioning comparison on exact v0.5.35 decode_parallel direct route:
# stock demand-zero vs #3871 block-sized MADV_POPULATE_WRITE vs 128 KiB chunked MADV_POPULATE_WRITE,
# both default and jcc32 builds, 12 balanced rounds on Wikidata x4, distinct-1200, and guards,
# plus separate unmultiplexed Comet Lake RFO/L2 perf stat pass. expect=30m.
# Mechanism evidence only; decides nothing in production.
bench-direct-prefault-128k-i9:
    bash research/composition-probes/direct-prefault-128k-i9/run.sh

validate-bench-direct-prefault-128k-i9:
    bash research/composition-probes/direct-prefault-128k-i9/run.sh validate
