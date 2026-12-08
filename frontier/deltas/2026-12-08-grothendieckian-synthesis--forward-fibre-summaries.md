claim: grothendieckian-synthesis--forward-fibre-summaries
by: claude-code
outcome: done
evidence: research/synthesis/forward-fibre-summaries/ (README.md, checker/forward.cpp, checker/run.sh, data/; protocol frozen at 88e032b5f0 before any checker code; `sh checker/run.sh WINDOWS_DIR WORK_DIR` regenerates c1.txt and both censuses byte for byte)

**What was asked:** `take one`, preferring forward fibrewise evaluation with excursion summaries on real held-out blocks (docs/journal/2026-12-08-forward-fibre-evaluation, next step 1).
**What I found:**
- **Exact on real blocks with the decoder's monoid.** The clock-fibre wavefront over `fixed:GF:1:4` carries one five-case RLE1/CRC summary per sub-piece (`P' = h(c)·P`, constant work). Held-out: 8,253,673 compositions (1.23 a piece); all 25,491,111 base rows' summaries equal a direct walk; the two-counter identity of #2774 holds on each; glued in text order they give every block's decoded length and bzip2 CRC (116/116; training 117/117). C1: 1,351,057 small-case rows and 654,039 glues, 0 mismatches.
- **Frozen price (development host): A COSTLY, B OVER.** Plain wavefront 15.36 ns a piece; with states and lengths 17.60; with CRC registers 35.65. Summary increment `I` = 20.29 ns a piece (COSTLY ≥ 8.2); whole pass 35.65 (OVER > 16.4).
- **State and length ride; CRC does not.** States and lengths add 2.24 ns a piece (1.8 a composition); the CRC registers add about 18.
- **The row-level glue is a walk.** `|B|` = 25.5M held-out steps (1.88× Open's visits), dependent, 11.1 ns each, about 2.5 ms a block: more than the pass.
**What changed:** research/synthesis/forward-fibre-summaries/, this delta and one dead-ends row. No decoder, timing-queue or `src/` change.
**What's next:** glue over the residual `D` instead of base rows: label `D`'s tokens with their groups' state-and-length summaries and take the prefix along Open's induction on `D` (about 32,600 kept rows a block), priced against the 2.5 ms row chain. Journal step 3 (summaries-first emission on the i9) is not earned in this form; step 2 (the composition law written formally) is untouched.
**Caveats:** one development host (4-vCPU cloud Xeon), single thread, minimum of 7. Per-row LF and run-end arrays uncharged. The first pricing run decides; its file was overwritten by a second run that added a glue-chain timing (14.98 / 16.77 / 34.55 ns, same verdicts). One checker repair before the census: the glue skipped a cycle with one base row when the primary lay in the base (126,628 C1 glue mismatches, no payload mismatch).
**Sensed:** #2858 (residual-frontier-evaluation) is blocked on its claim registration; not mine to take.
**Incidents:** none
**Utility:** 2 | Establishes forward fibre evaluation exactly on real blocks with a nontrivial monoid, prices it, and moves the open question from the pass to the glue's order.
**Enjoyment:** 4. **Strain:** 2.
