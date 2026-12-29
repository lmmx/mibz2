# The in-memory reader's lifecycle (research/composition-probes/inmem-lifecycle-consolidation):
# pinned sources, the plan, the frozen rule on synthetic grids, every arm built and checked byte for
# byte, ab's validation of the exact batch and one decode an arm and input. No timing.
validate-bench-inmem-lent-gap-i9:
    python3 -B research/composition-probes/inmem-lifecycle-consolidation/i9/validate.py gap --dry

validate-bench-inmem-lifecycle-i9:
    python3 -B research/composition-probes/inmem-lifecycle-consolidation/i9/validate.py lifecycle --dry
