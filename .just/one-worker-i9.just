# decode_parallel on the calling thread against 0.5.42 (research/composition-probes/one-worker-i9/i9):
# pinned sources, the cooperative plan, the frozen scorer on synthetic grids, the four binaries,
# `ab validate run` on a batch, and a real decode of every registered input by every arm. No timing.
validate-bench-one-worker-i9:
    python3 -B research/composition-probes/one-worker-i9/i9/validate.py --dry
