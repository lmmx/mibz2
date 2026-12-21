# Frozen paired i9 A/B confirmation + Comet Lake perf stat for the Resolution-V winning
# combination S* = arm15_RBSM (R+B+S+M) vs arm00_BASE (worker-kernel-stack):
# compares `par-fused,worker-kernel-stack` vs
# `par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2`
# across Wikidata x4 10T, Wikidata x1 1T, and all 5 breadth guardrails (text, runs, pattern,
# records, random at 10T and 1T) in default and jcc32 builds, exact registered reps (ROUNDS=12,
# STAT_REPS=10), scratch-built with --locked; ~8-10 min single-shot (expect=15m).
#   just submit bench-factorial-sstar-confirm-i9
bench-factorial-sstar-confirm-i9:
    bash research/composition-probes/factorial-stack-composition/confirm/run.sh

validate-bench-factorial-sstar-confirm-i9:
    python3 research/composition-probes/factorial-stack-composition/confirm/validate.py
