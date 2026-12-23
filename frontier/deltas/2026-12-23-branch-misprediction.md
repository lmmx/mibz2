claim: branch-misprediction
by: codex
outcome: done
evidence: bench-branch-misprediction-i9/20261219T132301Z-b9ab5926c2bc-batch-0000.tar.gz at origin/evidence f4caecfe544a2e586b603125b50dc9cf57d13c9d, SHA-256 d1d1b69b842c3990e27199c7342d988cd77774afbb463b3a936c54adef3c6334 checked, execution pin b9ab5926c2bc1b8a7222f4a7c9ee93deee3732a6, mechanism plan #3735. Structural checks at 0164e72d0a7fc7e0924d649e4dd2917b80239f30 in research/explorations/branch-misprediction/SPELL-TAIL.md and SpellTail.lean.
verdict: keep

**What was asked:** Read the i9 confirmation for #3734 and explain which returns take the expensive copy branches.
**What I found:** 28/28 cells exact on 233 blocks. BM11 over V6 and PB6 over P6 pass both published criteria. BM8/PB6 mechanisms have reached the worker stack (#3814, #3858). BM11 over BM8 saves only 0.166 ms in jcc32 on the older kernel. PB8 cycles disagree with wall. No new production nomination.
**What changed:** Closed the readback and proved the exact survival difference for long returns and the source decision balance. Multiplicity-weighted bands plus sparse edits recover the Program branch histogram without a row scan. Replaying the historical unchecked-to-checked suffix accounts for 341 uncounted LONGs on 30 blocks.
**What's next:** Feed exact L(16), L(64), L(128) into spelling diagnostics. A new production claim would need evidence over shipped BM8/PB6. No new recipe.
**Caveats:** More LONGs but fewer 64-byte loop trips per decoded byte on 95 Open blocks from four distinct windows. The five guard corpora do not enter Open. Counts do not predict misses by themselves. The planner screen uses historical prices.
**Incidents:** none
**Utility:** 2 | Reconciles all three LONG totals and supplies a visit-free exact counting method.
