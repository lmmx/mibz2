# Registered i9 PMU split of the LONG visit on the v0.5.35 spelling kernel (research only; decides
# nothing in production): per-visit mispredicts, cycles, cache levels and fresh-page kernel cycles
# on Wikidata x1 and two distinct-block chunks, default, jcc32 and 0.5.34 kernels, one pinned core.
# Predictions: research/explorations/long-visit-residual/pmu-i9/PREDICTIONS.md. expect=60m.
#   just submit bench-long-visit-pmu-i9
bench-long-visit-pmu-i9:
    bash research/explorations/long-visit-residual/pmu-i9/run.sh

validate-bench-long-visit-pmu-i9:
    bash research/explorations/long-visit-residual/pmu-i9/run.sh validate
