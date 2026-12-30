claim: p-fused-z-0540-i9-queue
by: claude-code
outcome: done
evidence: Benchmark runs 52610886971 (890a4995) and 52631839596 (98dda874); review 6552679547 on PR #4171

# Two corrections to the fused constructor's readback

The Callgrind counts in `2026-12-29-p-fused-z-0540-readback.md` are from a 1.19 MB `text` file, not the 2.38 MB one that the benchmark times, so they are not "the same decode". On the benchmark's file the default layout runs 398,927,566 instructions before and 398,928,584 after at one thread. In single runs at two threads it runs 0.12% more, and 0.06% more in the other layout. That rules out meaningful added work but not an effect of code layout. The benchmark at 890a4995 also read the MTF and RLE2 stage 6.1% slower, in code this change does not touch.

The rerun at 98dda874 read `text` at two threads slower again, 3.3% (0.2 to 6.4), and Louis accepted that loss for #4171 only.

In `research/composition-probes/p-fused-z-0540/results/faults-0540.txt` the label "careful read starts one byte late" is wrong: that fault is in the canonical key ordering of the table builder.

The i9 result and its verdict are unchanged.

incidents: none
