# Complete labelled exits on a cell index

The [joint receipt](../../composition-probes/cell-return-trace/README.md)
and [Lean file](../../composition-probes/cell-return-trace/Cells.lean)
connect a permutation's return times to the exact count of reads
at strip boundaries. Inputs are the shipped direct sorted strip
header, byte bases and primary split. Outputs give every band end,
destination and complete forward word.

STOP under the [registered](../../composition-probes/cell-return-trace/REGISTER.md)
fresh 0.5.35 gate. The best of three complete builders took
1.451× / 1.465× stock through seal on 116 held blocks. Even a
[free per-block choice](../../composition-probes/cell-return-trace/envelope.py)
among those arms and stock cannot recover 1 core-ms at ×4 on
the measured ratio table. No change to production or acceptance.
