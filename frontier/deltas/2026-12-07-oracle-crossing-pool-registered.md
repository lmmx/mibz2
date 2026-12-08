claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/oracle-crossing-composition/pool/README.md on research/oracle-crossing-pool at 465dd75a (frozen before any timing); 7 scorer tests; VM smoke

**What was asked:** with the timeline's SCANNER-WORK verdict and its optimistic ten-core screen fitting, does the existing whole-block pool (pooled-division, #2668) recover the 71 ms of restored real scanning in the faithful lending cell, with block discovery, chain verification and the last straggler inside the clock (owner and Dot, 09:17-09:23)?
**What I found:** nothing timed yet. On the VM smoke corpus all three arms decode exactly and the pool's construction replays match the stream arms'.
**What changed:** research branch research/oracle-crossing-pool: src/pooled.rs from master unchanged except one research hook binding each candidate's rank (the pool's own finder output, inside the clock) as the current block; the child checks, outside the clock, that the candidates are exactly the blocks, so the oracle's numbering does none of the splitter's work; each arm records its thread layout; scorer, tests, recipe bench-oracle-crossing-pool; this queue row.
**What's next:** ready tag at 465dd75a before Test and Miri finished, under the owner's instruction of 08:21 ("dont block on ci please"); the run is void if either fails at that pin. Then the frozen readback into leads 1 and 10.
**Caveats:** an oracle cell (construction and codes and order supplied); what crosses, if anything, is the pooled design with its own allocation of cores, not a scheduling change alone.
