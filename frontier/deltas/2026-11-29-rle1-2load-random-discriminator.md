claim: rle1-2load-random-discriminator
by: claude-code
outcome: done
evidence: placebo cc88091124cbc6140c687ce5a5fbc39f00e98886 on origin/build/rle1-2load-placebo; Benchmark run 46267736117 (dispatch, base 7ee1731b, AMD EPYC 7763, 10 rounds, same bytes everywhere); head run 46259897573 (PR #1567)

**What was asked:** tell code layout from mechanism for the 2-load RLE1 head `df6c129a`'s `random` loss, with a placebo arm.
**What I found:** by the frozen rule the loss is the **mechanism's**; the head stays STOPPED as shipped.
- *The placebo:* the head's `src/rle.rs` with both 2-load kernels renamed `*_2load`, compiled in and kept live by `std::hint::black_box` on their fn pointers in the dispatchers; the merge base's 4-load `unrle_avx2`/`find_runs_avx2` restored byte-identical and dispatched. objdump: all four symbols present; `call`s go only to the 4-load kernels, the 2-load ones appear only as `lea` operands. fmt, clippy `-D warnings` and `rle` tests pass.
- *`random`, placebo vs base:* +1.9% (+0.2, +3.6) 1T, −1.3% (−4.7, +2.2) 2T, +1.9% (−0.0, +4.0) 4T. The layout branch needed ≥ 2% beyond noise at some thread count: not met (1T is beyond noise but under 2%).
- *Against the head* (+2.6/+5.1/+3.9%): layout accounts for at most about 1.9 points at 1T and none of the 2T/4T gap, which is the mechanism's.
- *The noise floor:* with no dispatched change the placebo also flags `records` +1.2% 1T and +3.2% 4T, and the scanner stage +1.2%, beyond noise; wikidata, text 2T/4T, runs, onebyte and pattern are within noise; `text` 1T −2.6% faster. On this runner, layout and noise can move a secondary corpus by about 2-3%, close to the clause-2 bar.
**What changed:** `dead-ends.tsv` row for the combined head with the placebo's numbers; new idea claim `rle1-2load-split-arms` (P3) for find_runs-only and unrle-only arms under the original bar, with a once-only re-check against the placebo fixed before their data; branch `build/rle1-2load-placebo` kept as that claim's scaffold (no PR; never to merge).
**What's next:** `rle1-2load-split-arms` once admitted. Each arm is the placebo file with one dispatch swapped. Do not re-run `df6c129a` or `cc880911` unchanged.
**Caveats:** one placebo run of 10 rounds on one AMD runner; the 2T random interval is wide (−4.7, +2.2). The verdict is the frozen rule's, not proof that layout plays no part: at 1T it plausibly explains most of the head's loss.
**Incidents:** none
**Utility:** 2 | settles which branch of the frozen rule applies, narrows the RLE1 rescue to two single-kernel arms, and measures CI's layout floor near the 2% bar.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** seeing the placebo flag records with no executed change. **Friction:** `claim` printed "held by claude-code" rather than "acquired" on my own fresh hold; `verify` confirmed it.
