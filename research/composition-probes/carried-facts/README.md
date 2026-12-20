# Which facts should cross a decoder stage boundary?

Investigation `decoder-composition--carried-facts`. Frozen protocol, before
new counts or timings. See the [notebook](../../../docs/journal/2026-12-20-astra-codesign.md).

## Control and inputs

* Use Rust 1.99.1 (58cf8f9c3), locked release, plain and
  `-C llvm-args=-x86-branches-within-32B-boundaries`, on source
  `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de` with
  `par-fused,worker-kernel-stack,split-flatq`. Keep all three features.
  A separate comparison covers direct retained-rank construction.
  Give this screen no credit for that change or for work in the control.
* Use the i9-10900K Wikidata level-9 input, SHA-256
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`,
  431 blocks. Count the entire 233-block Open population. Scale single-copy
  changes by four. The first 117 Open blocks in file order supply new prices.
  The final 116 are held out for new timing comparisons. Preserve the costs of
  other routes. No saving on the other 198 blocks without evidence.
* The measured #3772 10-thread stack baseline is 101.13 ms (102.13 aligned).
  Use the #3780 incremental estimate for split-flatq, giving a conditional
  control of 95.79 ms (96.79 aligned). Anchor the **change** from
  `research/cost-map/plan.py` at that control. If a physical measurement
  supersedes it, keep the original and show the new anchor separately.
  Full decode only, 838,800,784 output bytes, 83.88 ms target.

## Selection rule

1. Survey 24 producer/representation/consumer triples. Check each against the
   recorded obstructions and against interventions in the control. Define
   counts in Lean, check executable counts against small examples independently
   and reconcile the full census with existing counts. Include inversions that
   look unlikely. The held-out *counts* are public inputs to the predictions.
2. Record an optimistic ceiling with the proposed work removed for free,
   respecting eligible counts and upstream/downstream dependencies. Then price
   all new work, including representation construction, validation, fallback,
   memory and any deferred work. Distinguish calibrated prices, machine floors,
   and explicit scenarios. Use training microkernels only for a price which
   could affect the screen. A one-sided STOP price credits every possible
   saving but can omit work only in the candidate's favour.
3. Rank by paid default-build predicted wall for the complete decode. Identify
   inadmissible or dominated designs and retain their numbers. A challenger
   needs at least 1 ms oracle room, a paid forecast saving at least 1% of the
   default wall, an aligned forecast in the same direction, and a concrete
   way to preserve the full contract. Freeze the complete table **before**
   writing any challenger. Test at most the first two qualifying mechanisms,
   breaking ties by lower peak live memory then identifier. No refitting to
   improve a rank after seeing held-out timing.
4. Require exact kernel output on all 233 Open blocks including the marked row,
   orders, emitted bytes, lengths and CRCs as applicable. Compare against the
   prediction before any adjustment and explain misses over two percentage
   points. Time both orders after warm-up, up to 11 price rounds and 15 paired
   kernel and worker rounds per build, isolated on one CPU. Report medians,
   wins and aggregate ratios. Test the whole paid worker including skipped
   blocks, guards, fallbacks and scratch. A sign reversal on either held-out
   worker build, an unexplained contract failure or no credible whole-wall gain
   stops prototype work. No transfer claim from local time.
5. If earned, port behind a default-off feature under ordinary ownership.
   Require whole-file parity, malformed and truncation behaviour, the
   applicable Lean proofs, B5 and independent review. A physical run requires
   separate frozen registration, reviewed exact pins, green checks, queue
   authority and verified signal. Budget for this investigation up to 18
   hours here and zero physical seconds until registration. Stop any attempt
   which violates these conditions. Record attempts and scoped failures.

## Prior work and novelty

[Obstructions](sources/stops.tsv) refers to physical line numbers in
`frontier/dead-ends.tsv` at `9ebec124a36cfb0286d43742515f06863ea182af`.
The line ranges partition the entire file after its header. Recheck with
`python3 -B research/composition-probes/carried-facts/sources/check.py`.
A change of price, threshold, feature set or processor does not constitute
a new mechanism. At least 15 entries must specify a concrete producer
and consumer operation for which the searches found no prior design.
Record the closest counterexample, and downgrade the novelty classification
when the same operation is found under an earlier name.
