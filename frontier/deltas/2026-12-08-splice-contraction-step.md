claim: decoder-composition--splice-contraction-step
by: claude-code
outcome: partial
evidence: research/composition-probes/splice-contraction-step/ (registration.md frozen at a7874170 before data; README.md; data/ with MANIFEST.sha256); recipe bench-splice-contraction-step; PR #2811

**What was asked:** swarm run 20261208T045053Z-aa92fc, `take one` preferring owner line III's remaining route: a cheaper per-row step inside Open's elimination (#2810 closed interval-first order by count; #2800's break-even is about 9.1 ns per step on its VM). VM timings are screens; the i9 decides.
**What I found:**
- **A splice step without rounds.** The residual's rows are single rows, so removing one is a doubly linked splice plus a word append. `splice1` removes every non-head row in one index-order pass and places every row in one reverse pass (`off[d] = off[par[d]] + lp[d]`), with no dependent load chain. Exact on every cycle with m <= 7 and every head and on random cycles to 116,600 rows.
- **Removing the rounds is worth about 8x.** At Open's size `splice1` takes 8.4 ns per row against 70 ns for the prescreen's round-based independent-set removal: the first non-chasing ranker in this harness within reach of the four-lane chase, and at or just under #2800's 9.1 ns bar.
- **The VM cannot decide it.** Both attempts are VOID at the decision cell after retry (chase spreads 1.5-2.1); chase-4 medians were 8.69 and 5.49 ns, so `splice1`/chase-4 was 0.97 and 1.54.
**What changed:** a research crate, a recipe in .just/bench.just and one queue row; no src/ or root Cargo edit.
**What's next:** read back the i9 bundle of `bench-splice-contraction-step` (ready tag at the CI-green pin of #2811) and apply the frozen rule in registration.md. STOP closes line III through a splice step. GO earns the real-map arm: Open's LIMIT 16 retained map and words, splice contraction with direct word scatter against the harness walk A7, emission charged.
**Caveats:** uniform random cycles with weights 1..=15 (no locality, no emission); the 9.1 ns bar is a VM figure from a different harness.
**Sensed:** CODE RED #2253 needs repo-write (external); the other live hold (staggered-phase-pool) does not overlap.
**Incidents:** none
**Utility:** 2 | Turns the last open route of line III into one decisive i9 kernel run, with an exact kernel 8x faster than the prior non-chasing ranker.
**Enjoyment:** 3. **Strain:** 1.
