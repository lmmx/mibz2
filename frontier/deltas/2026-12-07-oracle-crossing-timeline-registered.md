claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/oracle-crossing-composition/timeline/README.md on research/oracle-crossing-timeline at fa25974a (counters and rule frozen before any timing); 8 scorer tests; VM smoke

**What was asked:** is the 71.35 ms of restored real scanning the scanner's own work, or workers getting its output late (owner and Dot, 7 December 08:35)? And does the total busy work fit ten cores at all, as an optimistic screen for pooling the scan?
**What I found:** nothing timed yet. On the VM smoke corpus all four arms decode exactly and both traced arms' timelines are complete.
**What changed:** research branch research/oracle-crossing-timeline: the real-scanning child with each arm untraced and traced (the decoder's existing level-2 timeline over the timed decode only), system-wide cycles and ref-cycles beside the memory-controller counters, scorer, tests and recipe bench-oracle-crossing-timeline; this queue row.
**What's next:** ready tag at fa25974a before Test and Miri finished, under the owner's instruction of 08:21 ("dont block on ci please"); the run is void if either fails at that pin. Then the frozen readback into leads 1 and 10.
**Caveats:** an oracle cell (construction and codes and order supplied); the pool screen is optimistic (busy core-ms over ten cores, at comparable clocks) and omits block discovery, handoff and the last straggler.
