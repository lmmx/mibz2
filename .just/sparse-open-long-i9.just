# PR #4250's streaming reader on 0.5.43 against 0.5.43 on long files: time, CPU and peak RSS
# (research/composition-probes/sparse-block-open-route/i9-long): pinned sources, the cooperative plan,
# the frozen scorer on synthetic grids, the four binaries, `ab validate run` on the exact batch, and a
# decode of every input by every arm. No timing.
validate-bench-sparse-open-long-i9:
    python3 -B research/composition-probes/sparse-block-open-route/i9-long/validate.py --dry
