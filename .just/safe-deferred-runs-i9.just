# Long runs without new unsafe against 0.5.42, streaming (research/composition-probes/safe-deferred-runs/i9):
# pinned sources, the cooperative plan, the frozen scorer on synthetic grids, the four binaries,
# `ab validate run` on a batch, and a real decode of every registered input by every arm. No timing.
validate-bench-safe-runs-i9:
    python3 -B research/composition-probes/safe-deferred-runs/i9/validate.py --dry
