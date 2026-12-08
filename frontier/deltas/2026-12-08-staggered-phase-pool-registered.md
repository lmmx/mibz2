claim: decoder-composition--staggered-phase-pool
by: claude-code
outcome: partial
evidence: research/composition-probes/staggered-phase-pool/README.md on claude/project-thread-edz0tn at 63e6b219 (frozen before any timing); 6 scorer tests; library test false_candidates_stay_exact over gates 0-3 and read-ahead 0-8; VM smoke

**What was asked:** owner line I (decoder-composition lead 0, 8 December 03:19Z): same workers, blocks and cores; bounded scan-ahead, with the memory-heavy phase staggered so fewer workers contend at once; compared against the current pool and charging the extra buffering.
**What I found:** nothing timed yet. The three-arm VM smoke is libbzip2-identical in every arm. Arithmetic frozen in the registration: Huffman reading is about 150 of 870 summed core-ms, so nine saturated workers already average about 7.5 in the decode phase; a gate at 7 binds mildly, a gate at 6 needs each decode about 17% cheaper to break even, and reaching 83.88 ms needs about 115 core-ms less work, roughly the pool-against-stream decode gap (720 against 564).
**What changed:** research branch claude/project-thread-edz0tn, built on research/oracle-crossing-pool8 (e3707869): `decode_pooled_gated` in the research copy of src/pooled.rs (gate 0 runs the original worker loop unchanged), a three-arm child (PCa0nL control; PG7Ca0nL primary, gate 7, one block ahead; PG6Ca0nL secondary, gate 6, two ahead), scorer, tests, recipe `bench-staggered-phase-pool`; this queue row.
**What's next:** ready tag at 63e6b219 once Test and Miri pass there; read the bundle back against the frozen rule (primary wall class decides).
**Caveats:** master's src/pooled.rs is untouched (the pooled-buffer-affinity-i9 claim owns it). Gated workers pop the output buffer at decode time rather than at slot time; the free list is otherwise the control's.
