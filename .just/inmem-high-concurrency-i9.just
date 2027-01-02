# High-concurrency in-memory Read/lent delivery (research/composition-probes/inmem-high-concurrency-delivery/i9):
# pinned sources, the cooperative plan, the frozen scorer on synthetic grids, the four binaries,
# `ab validate run` on a batch, and a real decode of every registered input by every arm. No timing.
validate-bench-inmem-high-concurrency-i9:
    python3 -B research/composition-probes/inmem-high-concurrency-delivery/i9/validate.py --dry
