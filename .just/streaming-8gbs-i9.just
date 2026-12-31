# Unified progressive StreamPool on 0.5.42 master (research/composition-probes/streaming-8gbs):
# pinned sources, cooperative plan, frozen proportionate scorer on synthetic grids, all four
# arms built (D and J), ab validate run on the exact batch, and one decode of every registered
# input against its FNV-1a hash. No timing.
validate-bench-streaming-8gbs-i9:
    python3 -B research/composition-probes/streaming-8gbs/i9/validate.py --dry
