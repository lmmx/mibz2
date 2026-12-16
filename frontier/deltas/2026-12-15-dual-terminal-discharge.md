claim: decoder-composition--dual-terminal-discharge
by: codex
outcome: done
evidence: [12 executable layouts and the timed reader paths](https://github.com/lmmx/mibz2/tree/010f812def440cda2cb46402764271ffa4847326/research/composition-probes/dual-terminal-discharge)

Split upper gaps only at changes of byte and rank epoch. On meeting
two tagged tails the complete source, destination and length are known.
This eliminates both terminal lists. The final operands can be sealed
straight into a dictionary slot. A literal can wire from its tag alone.

The same-block diagnostic for the separate literal list took 93.851 ms
against 101.267 ms for a6 of #3472 with the same flat producer of #3488.
In 15 shuffled rounds of individual builds the charged stage medians
were 144.165 ms shipped, 148.006 flat, 120.685 flat with a6, 118.886
for direct pair sealing, 122.742 tagged tickets, 131.106 separate
literals. Even the best median failed the required 5% saving over a6.
The paired intervals are wide. No whole-pool claim or i9 request.

All 26,567,581 arrows matched by target and expanded word. Each finalist
passed 312 independent column checks (208 on the new path, 68 with epoch
cuts), 13,260 owned comparisons and 9,025 positive CRC rechecks. The
imported producer still needs B5 before reuse. No production edit.
