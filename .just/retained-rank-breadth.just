# Dry run for the retained-rank breadth cooperative plan (claim retained-rank-breadth, #3795),
# validating arm builds, digests, global rounds, and policy scoring without timed decoding.
validate-bench-retained-rank-breadth-i9:
    python3 -B research/retained-rank-breadth/validate.py
