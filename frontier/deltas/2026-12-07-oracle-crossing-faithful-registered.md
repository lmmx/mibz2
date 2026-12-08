claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/oracle-crossing-composition/faithful/README.md on research/oracle-crossing-faithful at 4203df92 (frozen before any timing; e3a5b510 failed Test only for dead code under cfg(test)); 7 scorer tests; VM smoke

**What was asked:** lead 10: the lending cell with MTF/RLE2 real, built without the ideal-mtf build's per-byte record count that lead 6a priced at 2.51 ms, so that the floor left for restoring codes and order, construction and scanning is known rather than bounded.
**What I found:** nothing timed yet. On the VM smoke corpus all three arms (SCa0L, SCa0nL, SCMa0L) decode exactly through fill_buf with no reader or scratch copy, the count off only in SCa0nL.
**What changed:** research branch research/oracle-crossing-faithful: lead 6a's per-pass switch ported verbatim (default on, so other builds are unchanged), a three-arm child, scorer, tests and recipe bench-oracle-crossing-faithful; this queue row.
**What's next:** Test and Miri passed at 4203df92; ready tag dispatched there (no pre-CI waiver for this lead), then the frozen readback into lead 1 and lead 10.
**Caveats:** an oracle cell (scanning, construction, codes and order ideal); lending is delivery through the block API, not a Read result.
