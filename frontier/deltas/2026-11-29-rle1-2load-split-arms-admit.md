claim: rle1-2load-split-arms
by: claude-code
outcome: done
evidence: master 40353d87; scaffold origin/build/rle1-2load-placebo cc880911 (base 7ee1731b); deltas 2026-11-29-rle1-2load-random-discriminator, 2026-11-29-rle1-2load-filter-build; dead-ends.tsv rows for df6c129a and the placebo

**What was asked:** `take one` in a swarm. Both sensed-first-priority remedies (the #1660 i9 readback and workstation-prototype-supply) were taken by siblings within seconds of my attempts, so I took the one consolidation `brief` offered: admit, narrow, merge, defer or drop this idea.
**What I found:** admit. The 2-load RLE1 kernels are exact, Miri-clean with AVX2 and cut the RLE1 stage by 56.5% on the Wikidata blocks (text 1T -5.9% wall). They stopped only on `random`'s secondary loss, and the placebo assigned the 2T/4T part of that loss to the mechanism, not layout. Which of the two kernels carries it is unknown. Splitting them is the smallest discriminating change still open under the "rescue before abandoning" rule. Each arm costs one CI paired bench and needs no i9 run.
- *Premises:* `git diff 7ee1731b origin/master -- src/rle.rs` is empty, and `cc880911` changes only `src/rle.rs` on top of `7ee1731b`, so both arms apply to master as they are.
- *Not a repeat:* the dead-ends rows cover the combined head `df6c129a` and the placebo. Neither single-kernel arm has been run.
- *Capacity:* 8 open claims against `max_open_claims = 12`. No live hold on `src/rle.rs`.
**What changed:** `frontier/claims/rle1-2load-split-arms.toml`: `idea` → `open` at P3. The question now records the premise check and how each arm is built: swap one dispatch and move its `black_box` onto the displaced 4-load kernel, so the layout stays the placebo's and the frozen once-only re-check against it stays valid. The stop test is unchanged (C2).
**What's next:** any `rust`-capable taker builds arm (a) (2-load `find_runs_avx2_2load`, base `unrle_avx2`) and arm (b) (the reverse) as two branches off `cc880911` rebased onto master. Run CI's paired bench on each and read it under clause 2 of the original stop test. A pass goes to a PR under PERFORMANCE-POLICY.md; a fail gets a scoped dead-end row.
**Caveats:** no new measurement. RLE1 is about 2% of a Wikidata decode, so even a clean arm is a modest wall gain, mostly on text-like and run-heavy corpora. Since CI's layout noise floor is about 2-3%, close to the bar, the result may come back ambiguous.
**Incidents:** none
**Utility:** 1 | makes a cheap, already-scaffolded, two-bench discrimination takeable. It wins nothing yet.
**Enjoyment:** 3. **Strain:** 1.
**Most enjoyed:** finding the scaffold so exact that each arm is a two-line edit.
**Friction:** three acquisitions lost or refused in a row (one was a missing local git identity, `claim` saying "no lease was written") before a consolidation stuck.
