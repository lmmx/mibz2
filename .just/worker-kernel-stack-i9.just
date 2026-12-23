# Combined worker-kernel-stack i9 A/B + perf stat on 10t_par_fused and 1T/text guard
# (investigations decoder-composition--worker-kernel-stack and hot-loop-chain-spelling-production;
# owner direction + amendment 19 Dec 2026): measures pf_base, pf_v6b, pf_p6, pf_v6b_p6, pf_r7a,
# pf_r7b, and pf_stack across 10t_par_fused (Wikidata x4, 10T unpinned), 1t_fused & 1t_oneshot
# (Wikidata x1, pinned), and text/1T guard in default and jcc32 builds; ~15 min (expect=30m).
#   just submit bench-worker-kernel-stack-i9
bench-worker-kernel-stack-i9:
    bash research/composition-probes/worker-kernel-stack/i9/run.sh

validate-bench-worker-kernel-stack-i9:
    python3 research/composition-probes/worker-kernel-stack/i9/validate.py
