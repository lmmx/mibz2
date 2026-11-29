claim: rle1-2load-random-discriminator
by: claude-code
outcome: done
evidence: PR #1590 (head cc88091124, not for merge), Benchmark run 46268075703 (PR event, base 7ee1731b); replicate dispatch run 46267736117 (unread artifact); #1567 run 46259897573
**What was asked:** tell layout from mechanism for the 2-load RLE1 kernels' `random` loss with a placebo arm, under the claim's frozen rule.
**What I found:** **layout.** The placebo is #1567's `src/rle.rs` with both 2-load kernels compiled in (kept by `black_box` on their fn pointers) and the base's 4-load kernels dispatched. `nm` shows all four kernels in `examples/ab`; the dispatched `find_runs_avx2` has the base's 3 `vpcmpeqb`. On CI (Intel Xeon Platinum 8573C, 10 rounds, base `7ee1731b`):
- `random` 1T +2.8% (+2.0, +3.7) slower; 2T +1.6% (−0.1, +3.4); 4T +1.9% (−0.3, +4.2). With no new code running, this clears the frozen ≥ 2% layout line at 1T.
- the RLE1 stage was +0.7% (−0.2, +1.6), so the old kernel ran;
- MTF+RLE2, byte-identical code, was +4.6% (+4.2, +5.0) slower on the Wikidata blocks. That is a layout shift in an unchanged stage, and MTF+RLE2 is ~55% of a `random` decode;
- wikidata 1T +0.7% (+0.4, +1.0) slower, and `records` 2T CPU +1.4%: the same footprint as the head's `random`/`records` rows.
**What changed:** PR #1590 (measurement only; to be closed unmerged). Claim `rle1-2load-random-discriminator` done. New claim `rle1-2load-layout-reregister` (idea, P2), with its bar frozen now: head vs placebo at the same base, then a section-2 adoption on master.
**What's next:** run `rle1-2load-layout-reregister` step 1 (Benchmark dispatch, ref `build/rle1-2load-filter-ship`, base `cc880911`). Separately, a ±4–5% move in a byte-identical stage on CI means a placement change alone can trip a 2% secondary bar for any `src/` change. Pinning hot-loop alignment would be a decoder-wide probe (an idea, not opened here).
**Caveats:** this runner was Intel; #1567's was an AMD EPYC 7763. The placebo shows that layout reproduces the loss on Intel. It does not rule out an AMD-only effect of the kernels themselves, which step 1 tests on whatever runner it gets. One placebo run; the other session's dispatch replicate (46267736117) is unread.
**Sensed:** another session pushed this same placebo (`cc880911`) to `build/rle1-2load-placebo` 4 minutes after I took the hold, without holding the claim, and dispatched a bench. I adopted its commit (it is on the original merge base, which is better than my master-based build) rather than pushing a duplicate. The integration's PR-body footer failed `no-ai-attribution` once; I stripped it and re-ran that job.
**Incidents:** none
**Utility:** 2 | unblocks a −56% RLE1 kernel: its secondary loss is placement, not the new code.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** a byte-identical stage moving +4.6% was the cleanest layout evidence available. **Friction:** the unheld duplicate push on my branch name.
