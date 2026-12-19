# par_fused production breadth screen (investigation decoder-composition--par-fused-10t,
# docs/team/PERFORMANCE-POLICY.md): compares par_fused_into and par_fused_inmem (--features
# par-fused) against shipped stream_default and inmem_default across text, runs, pattern,
# Wikidata x1, and Wikidata x4 at 1c_1t, 2c_2t, 4c_4t, all_4t, 6c_6t, all_8t, all_10t in
# default and jcc32 builds, with RSS, exact SHA-256, and malformed-input parity; ~8-12 min
# (expect=25m).
#   just submit bench-par-fused-breadth-i9
bench-par-fused-breadth-i9:
    bash research/composition-probes/par-fused-breadth/run.sh

validate-bench-par-fused-breadth-i9:
    python3 research/composition-probes/par-fused-breadth/validate.py
