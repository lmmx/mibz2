# Paired i9 A/B + perf stat for direct retained-rank construction on the merged worker stack
# (Candidate B, PR #3812): compares `par-fused,worker-kernel-stack` vs
# `par-fused,worker-kernel-stack,retained-ranks` across Wikidata x4 10T, Wikidata x1 1T, and all
# 5 breadth guardrails (text, runs, pattern, records, random at 10T and 1T) in default and jcc32
# builds, scratch-built with --locked; ~8-10 min single-shot (expect=15m).
#   just submit bench-retained-rank-stack-i9
bench-retained-rank-stack-i9:
    bash research/retained-rank-stack/i9/run.sh

validate-bench-retained-rank-stack-i9:
    python3 research/retained-rank-stack/i9/validate.py

# Targeted default-build Wikidata x4 10T rerun (40 paired AB/BA rounds) to tighten the CI
# from bench-retained-rank-stack-i9; scratch-built with --locked; ~3 min (expect=10m).
#   just submit bench-retained-rank-stack-x4-default-i9
bench-retained-rank-stack-x4-default-i9:
    bash research/retained-rank-stack/i9/run-x4-default.sh

validate-bench-retained-rank-stack-x4-default-i9:
    python3 research/retained-rank-stack/i9/validate_x4_default.py
