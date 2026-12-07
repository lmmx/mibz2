claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/oracle-crossing-composition/realscan/README.md on research/oracle-crossing-realscan at c5ebbad4 (frozen before any timing); 7 scorer tests; VM smoke

**What was asked:** the first real stage to restore into lead 10's faithful lending cell (78.39 ms, margin 5.49 ms): real scanning, the only stage restorable before lead 8 has a producer for codes and order.
**What I found:** nothing timed yet. On the VM smoke corpus both arms decode exactly, the real-scanning arm scanning every block and the control replaying them, with no reader or scratch copy and no per-byte count.
**What changed:** research branch research/oracle-crossing-realscan (root crate unchanged from 4203df92): a two-arm child, scorer, tests and recipe bench-oracle-crossing-realscan; this queue row.
**What's next:** ready tag at c5ebbad4 before Test and Miri finished, on the owner's explicit instruction (7 December 08:21, "dont block on ci please"); the run is void if either fails at that pin. Then the frozen readback into leads 1 and 10.
**Caveats:** an oracle cell (construction and codes and order still ideal); scanning and construction were found to mask each other in the ideal-parts matrix, so this prices scanning with construction ideal, not scanning in general.
