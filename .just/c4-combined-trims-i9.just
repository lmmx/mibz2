# PR 4274's trims and the live-chain drain on exact 0.5.43 (research/composition-probes/c4-combined-trims):
# pinned sources, the plan, the frozen rule on synthetic grids, all four arms built, their machine
# code compared, ab's validation of the exact batch and one decode of every input against its
# registered output. No timing.
validate-bench-c4-combined-trims-i9:
    python3 -B research/composition-probes/c4-combined-trims/i9/validate.py --dry
