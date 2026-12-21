# Pre-held rule and workstation decision

Frozen 21 December 2026, before any held cost analysis or target timing.
This is comparative development, with the feature disabled by default.
The production route is independent of corpus, block identity, prior
decodes and CPU model.

## Predictions from training only

The original split gave 271 training blocks (256 Wikidata) and 181 held
blocks. The input is one copy per file. The x4 workload is only used at
the final full decode. Each source group stays together.

| Training saving after charge vs RBS, % | default optimistic | default cross-sweep | jcc32 optimistic | jcc32 cross-sweep |
|---|---:|---:|---:|---:|
| Wikidata | 7.66 | 0.37 | 6.97 | −1.76 |
| text | 29.39 | 28.82 | 30.56 | 24.76 |
| runs | 2.91 | −1.81 | 11.66 | 12.64 |
| pattern | 10.51 | 6.81 | 2.92 | −3.49 |
| records, random | <0 | <0 | <0 | <0 |

Wikidata choosing only between the two controls gives −1.88% and −1.39%
cross-sweep. The whole counted branch costs 2.26 and 2.78 ns per Wikidata
block, including the consumer call. Do not switch Open internals based
on these timings. Use no new column inversion. The repeat coverage oracle
and the text gain earn the following single rule. The supplied-size result
on the lone runs block varies strongly by layout (0.555 and 1.328 times
S*). The bounded hint wins on the independent short-block comparison,
21.647 ms vs 27.504 ms summed over 20 short originals in two layouts.
These synthetic data are calibration only.

1. Keep the scanner, compact front, original pointer checks and exactly
   the existing count and dense-cap admission. Every admitted block uses
   R+B+S. Keep the normal recovery for any later refusal. Column blocks
   and blocks under 4,096 rows keep their ordinary implementation.
2. For a count refusal with 64r < n, attempt the bounded repeat proof from
   the README on the records. Stop at 64 maximal runs, 32 steps per
   lookahead and 1,024 non-copied steps. Any failure restores the normal
   Segmented path. A success still needs the ordinary RLE1 and CRC.
3. For the remaining pre-induction refusals, use Segmented into a reusable
   byte vector followed by out-of-place RLE1 and CRC in the worker's
   borrowed result. Below 65,536 rows only, a possible long run (four
   equal bytes followed by a byte ≥128 in the first 256 bytes after
   inversion) reserves the format bound plus 384 bytes. The hint changes
   capacity only. The standard checked expansion owns the actual result.
   If this attempt fails, replay the original inversion and error path.

Predict near parity with S* on Wikidata, records and random, improvement on
text and pattern, and higher uncertainty on runs. Test these on a fresh
paired grid on both layouts. Attribute neither single-core differences nor
statistical associations to a particular microarchitectural cause.

Stress test by leaving each corpus completely out, retaining the given
fixed S* incumbent. Refit inclusion of the two optional consumers on the
other training rows only. Enable sparse only with a remaining ≥95%
coverage witness and ≥1% cross-sweep saving in at least one layout on
sparse training rows. Enable staging if the sum of eligible staged medians
over both layouts, plus the branch cost, beats stock by ≥1% on the
remaining dense training refusals. Keep the independently calibrated
allocation hint with staging. Evaluate each withheld file on its full
originals. Where a family is absent, price S* plus the measured charge
on that family. State which folds have no supporting example. These
counterfactual folds are stress tests, not additional physical runs.

## Frozen workstation comparison

Use the pinned v5 clock without edits, one full verifying warm decode per
process, the same checked block delivery, endpoints, no stream fallback
and the entire unpinned recycled-buffer 10-thread decode inside the timer.
No replay, timing probe or development instrumentation in a clock. Use the
v5 six input digests and repetition factors, including 838,800,784 output
bytes for Wikidata x4. M (`atlas-magic-avx2`) and
`par-fused,worker-kernel-stack` are always on. Fixed downstream base
adds nothing, star adds RBS, route adds the opt-in consumer to star.
Use locked Rust 1.99.1 release, default and jcc32. All six clocks rotate
and reverse together, 144 complete rounds (four batches of 36, one
warmup round and 60 s settle per batch). This gives twelve complete
order cycles. No drops, substitutions or outlier rules.

Score as `i9/score.py`. Require the complete checksum-verified cooperative
grid and receipt, exact pin, canonical hashes, equivalent environment,
checks of compiled code and the same binaries throughout. Compare the
paired geometric mean of wall ratios, lower is faster. Report medians in
ms. For each contrast take the wider log-scale two-sided 95% Student
interval using either 144 pairs or twelve cycle means. Under the original
v5 star/base pair variability the ordinary interval half width at this
size would be about 0.56 and 0.90 percentage points on Wikidata.
The estimate informed the sample size only.

* In each layout, require the upper Wikidata ratio vs matched base <1
  and all five breadth point ratios ≤1.015 against **both** controls.
  Peak RSS ≤1.10 times base in every cell. Report it vs star too.
* Either achieve a clear Wikidata gain (ratio ≤0.990 vs star with upper
  bound <1 in both builds), or retain the gain within a **1.0% point
  margin** (ratio ≤1.010 vs star with upper bound ≤1.015 in both)
  and resolve both vulnerable guards (runs and pattern each <1 vs both
  controls with upper bound ≤1.015, in both layouts).
* Require exact corpus outputs, unchanged rejection and stream recovery
  on differential tests. No new unsafe code. A failed check calls for
  diagnosis and a substantively different candidate under the remaining
  budget. No moving these thresholds against observed target data.

The time cap for the first experiment is 1,800 active seconds. No
fresh-buffer or release inference and no change to the factorial
confirmation or 0.5.35 gate.
