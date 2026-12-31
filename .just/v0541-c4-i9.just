# C4 on exact 0.5.41 (research/v0541-10gbs): pinned sources, the plan, the frozen rule on synthetic
# grids, all four arms built, their machine code compared, ab's validation of the exact batch and
# one decode of every input against its registered output. No timing.
validate-bench-v0541-c4-i9:
    python3 -B research/v0541-10gbs/i9/validate.py --dry
