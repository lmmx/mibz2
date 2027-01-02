# The in-memory pool's joined front end at two and three threads (research/composition-probes/inmem-low-threads/i9):
# pinned sources, the cooperative plan, the frozen scorer on synthetic grids, the four binaries,
# `ab validate run` on a batch, and a real decode of every registered input by every arm. No timing.
validate-bench-inmem-low-threads-i9:
    python3 -B research/composition-probes/inmem-low-threads/i9/validate.py --dry
