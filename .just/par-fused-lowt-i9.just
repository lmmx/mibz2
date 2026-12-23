# par_fused 1-4T (+ all_6t) breadth screen & all_4t spare-core parity attribution
# (claim par-fused-lowt-breadth, owner amendment 19 December 2026): paired i9 A/B comparing
# shipped stream_default and inmem_default against strict par_fused (threads total OS threads)
# and spare-core parity par_fused_spare ((threads+1).min(phys) total OS threads on unpinned
# 2 <= threads < phys_cores) across text, runs, pattern, Wikidata x1 and x4 at 1c_1t, all_1t,
# 2c_2t, all_2t, 3c_3t, all_3t, 4c_4t, all_4t, all_6t in default and jcc32 builds, with peak
# OS thread telemetry, CPU/wall utilization, RSS, exact SHA-256, and malformed-input parity;
# expect=25m.
#   just submit bench-par-fused-lowt-i9
bench-par-fused-lowt-i9:
    bash research/composition-probes/par-fused-lowt/run.sh

validate-bench-par-fused-lowt-i9:
    python3 research/composition-probes/par-fused-lowt/validate.py
