# bench-worker-stack-split-flatq-i9: paired i9 A/B + L2 residency measurement comparing
# `par-fused,worker-kernel-stack` (stack) vs `par-fused,worker-kernel-stack,split-flatq` (stack_sf)
# on Wikidata x4, Wikidata x1, and PERFORMANCE-POLICY breadth corpora, default and jcc32 (~8 min, expect=25m).
#   just submit bench-worker-stack-split-flatq-i9
bench-worker-stack-split-flatq-i9:
    bash research/composition-probes/worker-stack-split-flatq/run.sh

validate-bench-worker-stack-split-flatq-i9:
    python3 research/composition-probes/worker-stack-split-flatq/validate.py
