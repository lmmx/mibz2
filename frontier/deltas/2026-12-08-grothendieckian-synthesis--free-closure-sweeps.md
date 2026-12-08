claim: grothendieckian-synthesis--free-closure-sweeps
by: claude-code
outcome: done
evidence: research/synthesis/free-closure-sweeps/ (README.md with the protocol frozen at 4d81076c1b before measurement, sweeps.py, summarise.py, dump_columns.rs, data/)

**What was asked:** `take one`, preferring journal swarm task T2 (initial free closure and streaming sweeps) in docs/journal/2026-12-08-routing-and-spelling. Run 20261208T181813Z-ab99f2.
**What I found:**
- **Exact.** 5,350 small single-cycle columns: right-to-left sweeps, left-to-right sweeps and the worklist closure all equal `wake_rule_check.closure_global` in count and collapsed final geometry. On all 233 blocks the three arms agree, end quiescent, and F and r equal MONODROMY's `free_steps` and `runs` block by block.
- **Initial free closure:** 13,584,524 moves, 0.8972 per run, 0.7016 of the recorded largest-cell schedule (19,363,539).
- **SWEEPABLE.** One right-to-left streaming sweep takes 94.87% of the closure (92.4–97.7% per block); two take 99.40%; the closure completes in 4–9 sweeps (median 5), at 1.31 corner tests per move (worklist 1.17). So one pass performs about 0.666 of the whole recorded induction.
- **Direction matters.** Left-to-right: 86.1% in one sweep, closure in a median 26 sweeps (max 118), 2.65 tests per move. The move definition explains it: each move's slid corner appears at c − w_min, left of c, so slide chains are met in the same right-to-left pass.
**What changed:** research/synthesis/free-closure-sweeps/, this delta, one outcome line in the programme claim. No decoder, timing or queue change.
**What's next:** T3 (journal): whether the post-closure 30% (paid steps and their re-closures) also streams, e.g. RL sweeps with a paid step at quiescence; and the instruction cost of a sweep step against the worklist's (T5).
**Caveats:** counts only; a heap stands in for a row-ordered scan of the corner list; the frozen README omitted the (a)–(d) form, stated after the fact as (b).
**Sensed:** CODE RED #2253 (external, needs repo-write) not independently takeable.
**Incidents:** none
**Utility:** 3 | Answers T2 directly: the bulk of the free-first induction is one streaming pass, which bounds the lane design's sweep cost.
**Enjoyment:** 4. **Strain:** 1.
