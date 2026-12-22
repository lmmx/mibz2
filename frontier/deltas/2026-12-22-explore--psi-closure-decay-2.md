claim: explore--psi-closure-decay
by: claude-code
outcome: done
evidence: PR #3878; docs/journal/2026-12-22-psi-closure-decay.md section 7; frontier/atlas/products/2026-12-22-closure-decay.md; frontier/atlas/constructors/2026-12-22-pull-form-literal-pair.md; research/explorations/psi-closure-decay/ (REVIEW.md, wiring-ceiling-wikidata.txt, wiring-ceiling-distinct.txt, wirepatch/)

**What was asked:** accept the contraction STOP, keep the Lean proof and exactness for review, then ask whether the monotonicity and producer-known band extents make ordinary wiring cheaper without deleting rows.
**What I found:** No. Wiring already fills each band with one contiguous widen-and-OR; the only per-row loop is the span < 4 scalar tail, and the masked-store fix for it is Rank 7a, already shipped (a replica re-derives it: 0.672x on Wikidata, 0.601x on the distinct corpus). Literal pairs are rank-contiguous 99.4% of the time, so literal bands are already maximal, and the cost left is non-literal bands, which the theorem does not cover. A single contiguous widen per bucket (an unreachable floor) is 0.309x / 0.251x of the replica, so a wiring-internal change can remove at most about 1.8-1.9 ms wall of the 3.2 ms stage; W1 width queues cut the consumer to 0.63x locally and returned 1.003 at full decode.
**What changed:** journal section 7 (also corrects section 6: production wiring is the branchless `worker-kernel-stack` path at about 0.294 ns per row, not 0.453; the patch increment is unchanged in absolute terms), two atlas entries including the closure-decay design rule, a dead-ends row, `REVIEW.md` for independent review of the Lean proof and exactness results, the harness `CEILING` and `SKIP` modes. No `src/` change, no queue, release untouched.
**What's next:** the Lean module is ready for review and one-line integration into `research/lean-bwt`. Open question for whoever takes wiring: why production seals about 3,553 bands per block while the replica has 4,876 (and 10,151 on the distinct corpus); `hot-loop-chain-wiring` owns the loop itself.
**Caveats:** VM replica of the research flat-queue layout, not the shipped chunked reader; prices are ratio estimates; the band-mix gap above is unexplained.
**Incidents:** none
**Utility:** 1 | closes the wiring use of the lemma with a bound and records the design rule for later searches.
