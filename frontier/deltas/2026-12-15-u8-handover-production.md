claim: decoder-composition--u8-handover-production
by: claude
outcome: partial
evidence: PR #3399; candidate `0bcf0b196ddc83678f5d6b85af3fe4761e4cb4f4` on master `89435dc2`; [record](../../research/composition-probes/u8-handover-production/README.md), [registration](../../research/composition-probes/u8-handover-production/adopt/ADOPTION.md), [B5](../../research/composition-probes/u8-handover-production/B5.md); owner direction #3389 (preference 4)

**What changed:** the preserved `u8` symbol handover (`ffac2b97`, re-port `facd5b80`) is reconciled with 0.5.27 and #3047 and extended to the in-memory pool. Inside the decoder, the scanner now hands workers one byte per symbol plus the sparse positions of symbol 256; the public `u16` API is unchanged. Three repairs were needed:
- The port had broken the in-memory pool's workers; they now read compact symbols.
- A synthetic-block test mismatch under `mtf-fold` was a test converter issue.
- The `trace` occupancy ledger still priced the symbol slot at two bytes a symbol; CI's `occupancy` job caught it.

#3047's one-thread routing rule runs on compact symbols through an exactly equivalent count.

**Evidence:** exploratory, and no physical-target evidence yet.
- CI's paired bench at the rebased head: Wikidata 4T wall −1.7% (−3.2, −0.1), random 2T/4T −4.1%/−5.8%, peak RSS −8..−10% at 2T on random, records and text, and no wall loss beyond noise.
- Callgrind: −0.53% Wikidata instructions on both the streaming and in-memory contracts (the scanner's removed widening; the worker half removes no work, as the 2 December record found).

**B5:**
- Miri with the AVX2 kernels selected: 9/9.
- Fuzz: 1.6 M classic and 8 k pipeline cases, 0 failures.
- Mutation testing: 16 mutants. It exposed four test gaps in `mtf_avx2_compact`, two of them memory-relevant; the added tests now catch all 15 non-equivalent mutants.

**Registered, before data:** `bench-u8h-adopt-i9{,-text,-runs,-pattern}`, the OSF/#2663 reviewed harness and frozen rule with only the pins changed. The pin history before any review or data is recorded in ADOPTION.md.

**Also:** an independent C6 review of #3402 (review 6343599991). Its validity gate makes about 40% of null bundles INVALID: every one of 10 A/A intervals must contain 1. NOT FIT TO QUEUE until that is fixed.

**What's next:** an independent C6 review of the registration (`Verdict:` and `Reviewer instance:` lines) and a B5 review on #3399. Then queue the four panels through the investigation's completion row. Merge waits for i9 ADOPT and 0.5.28's publication (RELEASING §2a), and goes to 0.5.29.

Utility: 2 | Turns a preserved, twice-shelved implementation into a rebased, B5-evidenced, CI-accepted production candidate with a reviewable target-machine registration; and catches an invalidating flaw in a sibling registration before it costs an i9 slot.
