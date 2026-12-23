# Dry run for the frozen 2^(6-2)_IV factorial composition cooperative plan
# (decoder-composition--factorial-stack-composition), validating schema, digests,
# all 32 arm mappings, synthetic scoring, and two real builds with #3820 asm checks.
validate-bench-factorial-stack-i9:
    python3 -B research/composition-probes/factorial-stack-composition/i9/validate.py
