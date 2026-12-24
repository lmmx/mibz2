# Frozen i9-10900K screen: physical wall-time transfer of the #2391 and #2392 decoder compositions
# (docs/journal/2026-12-03-composition-transfer/registration.md).
bench-composition-transfer *args:
    bash bench/composition-transfer/run.sh {{ args }}

# Dry run for the comparative-development plan, with no timed decoding.
validate-bench-retained-rank-i9:
    python3 -B research/retained-rank-transfer/validate.py

# Exact #3780 control and width-queue pins, no timing in validation.
validate-bench-width-queue-i9:
    python3 -B research/width-queue-transfer/validate.py

# Validate both reader binaries, their disassembly and the complete transfer grid without timing.
validate-bench-seq-rank-settle-i9:
    python3 -B research/composition-probes/seq-rank-settle/verify.py
    python3 -B research/composition-probes/seq-rank-settle/i9/validate.py
