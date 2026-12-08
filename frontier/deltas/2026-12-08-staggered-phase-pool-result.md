claim: decoder-composition--staggered-phase-pool
by: claude-code
outcome: done
evidence: evidence branch staggered-phase-pool/run-20261208T044811Z.tar.gz (sha256 050abd0a…dd1147d, evidence 8d7049e0, pin 63e6b219; Test and Miri green at the pin before the ready tag); research/composition-probes/staggered-phase-pool/{README.md,findings.tsv} on claude/project-thread-edz0tn at 572b6ed3; the frozen scorer, re-run from the bundle, reproduces outcome.txt

**What was asked:** owner line I: same workers, blocks and cores, bounded scan-ahead, the memory-heavy phase staggered so fewer workers contend at once, against the current pool, charging the extra buffering.
**What I found:** STOP. Gating the decode after Huffman reading to 7 of the nine pool workers, a gated worker reading one block ahead, is slower and moves more memory: 115.31 against 99.29 ms, paired 1.1223 [1.0638, 1.1840]; +0.421 GB per decode [0.184, 0.658]. Gate 6 with two ahead: 125.40 ms, 1.2183; +0.323 GB. No round of any arm reached 83.88 ms. Whole-process CPU is flat and peak RSS rises 11 to 16 MiB: the gate removes no work, workers wait at it, and read-ahead symbols are evicted and read back.
**What changed:** the result on the research branch (README result section, findings.tsv); a scoped dead-ends row; the queue line removed (the ready tag is retired with this delta).
**What's next:** with pool8 (one worker fewer: less traffic, flat wall) this closes schedule changes at the pool's phase boundary as a route to the +27% per-block decode inflation. Lead 0a (per-block counters, pool against stream at equal workers) is the open question before another schedule; 0b (footprint) is untouched by this result.
**Caveats:** the research copy of src/pooled.rs only; master's pool is unchanged. One gate shape (a counter under a mutex, no ordering by block index); a gate ordered by block could change waits but not the added traffic or the flat CPU.
**Utility:** 3 | closes owner line I's question with a clear scoped STOP on the target machine.
