claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/oracle-crossing-composition/pooltrace/README.md on research/oracle-crossing-pooltrace at ba6faa7d (counters and rule frozen before any timing); 6 scorer tests; VM smoke

**What was asked:** where the pool's 27 ms gap to its optimistic screen and its extra 1.65 GB per decode go: output and symbol buffer allocation (counted separately), how long finished blocks wait for in-order delivery (not just the peak), window waits and the delivering thread, with the untraced pool as the paired control (owner and Dot, 09:33-09:35).
**What I found:** nothing timed yet; the VM smoke is exact and its timeline complete.
**What changed:** research branch research/oracle-crossing-pooltrace: timeline marks and buffer counters in src/pooled.rs behind the research trace feature (counted only while the trace is on), named pool workers, a two-arm child, scorer, tests, recipe; this queue row.
**What's next:** ready tag at ba6faa7d before Test and Miri finished, under the owner's instruction of 08:21; void if either fails at the pin. The readback names one next change, paired against the pool.
**Caveats:** counts name suspects; the memory-controller counters decide whether a later change cuts DRAM traffic.
