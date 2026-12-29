# Peak diagnostic only

Every `wait4` peak in [the compatibility run](results/small.tsv) was
**35,904 KiB**, including all 288 stock observations across three inputs.
The original stock x1 was near 24,900 KiB. The compatibility launcher
reads complete inputs to verify them before forking. An inherited
pre-exec high water mark can hide every difference in this range.
Treat that resource column as censored. Do not interpret a printed
1.00000 as evidence of equal memory.

Take three peak-only observations per arm, layout and input, cycling
B P U, P U B, U B P. Same release executables, same files and CPU,
a small Python parent, bounded hash reads. Record its own high water
mark. Require the child peaks to exceed it. Discard all timing output
at the source. No added time samples, score revision or candidate
change, regardless of result. Report the median peak ratio for each
cell separately against the same 1.10 concern level. This diagnostic
cannot rescue the timing verdict. In particular U missed both x1
upper bounds and P lost on level 2.
