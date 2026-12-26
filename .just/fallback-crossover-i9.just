# Registered i9 calibration of `forward-fallback`'s crossover: from how many rows of concurrent fallback
# inversions the smaller table is used, three full blocks or four, against the build without it. Text and
# `pattern` at 1 to 20 threads through both APIs, and every guard of bench-forward-fallback-adopt-i9, whose
# OWNER OR REPAIR verdict it answers. Rule and predictions:
# research/composition-probes/fallback-forward-table-cost/crossover/README.md. expect=65m.
#   just submit bench-fallback-crossover-i9
bench-fallback-crossover-i9 ROUNDS="12":
    bash research/composition-probes/fallback-forward-table-cost/crossover/run.sh "{{ROUNDS}}"

validate-bench-fallback-crossover-i9:
    bash research/composition-probes/fallback-forward-table-cost/crossover/run.sh 12 validate
