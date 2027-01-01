# The chunk-indexed streaming reader against 0.5.42 (research/composition-probes/stream-critpath/i9):
# pinned sources, the cooperative plan, the frozen scorer on synthetic grids (wall, last byte and
# peak RSS), the four binaries, `ab validate run` on the exact batch, and a real decode of every
# registered input by every arm. No timing.
validate-bench-stream-critpath-i9:
    python3 -B research/composition-probes/stream-critpath/i9/validate.py --dry
