# Can short chains share a four-byte link?

**STOP, 24 December 2026.** The strongest construction removes
7,117,170 of 26,567,581 original visits per Wikidata copy without a
second graph pass. On held-out blocks its minimum target is 3% less
time on fresh `decode_parallel` x4. The added construction cost alone
exceeds its allowance, even with free support for the new dictionary
and RLE1 edits. No hardware request or decoder change.

[Registration](../../../research/permutation-constructor-probes/radix-inline-wire/REGISTER.md)
· [Operator and cost equations](../../../research/permutation-constructor-probes/radix-inline-wire/README.md)
· [Raw file digests](../../../research/permutation-constructor-probes/radix-inline-wire/SHA256SUMS)
· [Split results](../../../research/permutation-constructor-probes/radix-inline-wire/summary.txt)

Investigation `permutation-constructor-golf--radix-inline-wire`. A new
constructor, unpriced for atlas adoption. It targets the restricted
four-byte, no-compaction case left open by #3929 at `45291878d40e`.
Construct once in normal queue order, retaining a short successor's
target by arithmetic directly on a packed link. This leaves m physical
slots and V visits, with V = m minus the number of successful prepends.

## Last 116 Open blocks, 13,525,480 retained rows

Matched local 1-core elapsed times on Xeon Platinum 8573C, rustc 1.99.1.
The baseline is the actual shipped AA wiring loop. Each row sums per-block
medians of 12 balanced rounds. Aligned numbers use the x86 JCC32 control.
The final column applies the provisional i9 0.294 ns/row price to the
incremental wiring ratio and the 0.5.35 model to V. Positive means slower.

| Constructor | Visits removed | Control → arm, default ms | Control → arm, aligned ms | Model wall change, default / aligned |
|---|---:|---:|---:|---:|
| 16 symbols, pairs | 1,001,867 | 12.33 → 51.62 | 13.23 → 66.56 | +5.02% / +6.90% |
| 16 symbols, triples allowed | 1,176,057 | 12.33 → 54.47 | 13.23 → 73.45 | +5.18% / +7.70% |
| R, 96 symbols, pairs across queue boundaries | 3,588,664 | 10.68 → 76.46 | 11.50 → 80.42 | +6.37% / +6.01% |

The narrower constructions cannot reach 3% even with zero overhead.
The rescue's 26.53% reduction in visits is worth at most 6.08% under
the optimistic projection. To retain 3%, the allowed addition is **0.489
ns per original row** (0.197 if the unexplained 117 ms of spelling
CPU stays fixed). The ratio transfer gives 1.811 and 1.763. The
0.453 sensitivity gives +13.75% and +13.19% projected walls.

Elapsed times on this shared guest are noisy, especially the aligned
training arm. As a post hoc sensitivity only, replacing every block
median by its minimum for both sides gives held-out R ratios of 3.98
and 3.69. Both still exceed 1 + 0.489 / 0.294 = 2.66. The frozen
medians stand. These are constructor measurements and model projections.
There is no measured 10T wall or counter attribution.

All three variants matched old targets and expanded words, primary
cycle and 96 anchors, AA intervals and m on all 233 real blocks in both
builds. The shared guardrail panel has zero other 10T Open blocks.
The experiment does not validate consuming this representation in
RLE1, malformed-input handling or public output. A future candidate
must cover those costs within the same budget. No reopening on a
different byte ordering alone.
