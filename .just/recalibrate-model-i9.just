# The performance model after a release (docs/RELEASING.md §5d; research/cost-map/recalibration/README.md).
# What a release's code does, counted under Callgrind: no clock, any Linux x86-64 with AVX2. ~1.5 minutes on four CPUs.
recalibrate-ledger TAG:
    python3 -B research/cost-map/recalibration/recalibrate.py ledger {{TAG}}

# Which prices, counts and stage timings TAG invalidated, and the queue row for the i9 run it needs, if any.
recalibrate-plan TAG:
    python3 -B research/cost-map/recalibration/recalibrate.py plan {{TAG}}

# Check a returned bundle's calibration and held-out validation from its samples, and publish them.
recalibrate-publish BUNDLE EVIDENCE:
    python3 -B research/cost-map/recalibration/recalibrate.py publish "{{BUNDLE}}" --evidence "{{EVIDENCE}}"

# The physical run on the i9: the unmodified release sampled by stage, then held-out files whose
# walls are predicted before they are timed. MODES is `all` or modes joined by `+`. Decides nothing in production.
bench-recalibrate-model-i9 TARGET REFERENCE MODES:
    bash research/cost-map/recalibration/run.sh {{TARGET}} {{REFERENCE}} {{MODES}}

validate-bench-recalibrate-model-i9 TARGET REFERENCE MODES:
    python3 -B research/cost-map/recalibration/validate.py {{TARGET}} {{REFERENCE}} {{MODES}}
