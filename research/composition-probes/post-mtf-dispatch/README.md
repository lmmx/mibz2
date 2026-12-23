# Routing after MTF/RLE2

Investigation `decoder-composition--post-mtf-dispatch`, opened 21 December 2026.
This record starts before the first local comparison. Parent
`d22f44bb18ea848585a7be6b99039d8076167fc2` has identical Cargo and decoder
sources to the v5 head `1b0559ded49b8db768ea1b15fd95e8f22ece7794`.
The [v5 scorer](../factorial-stack-composition/v5/score.py) on the final
four-batch bundle at `9660fcf1529ebd408817a154158f1d6617020191` reproduces
the HOLD (default runs 1.0255 and pattern 1.0226). Its BASE has M off.
Neither that comparison nor its separate confirmation measures our base.

## First screen, frozen before timing

Can a decision made *after* the compact front pay for itself on the actual
recycled worker? The [prior probe](../../explorations/representation-programme)
measured construction on Open blocks. Here the cut is earlier, and the
timer runs through settlement and block CRC on every original block.
Use Rust 1.99.1, locked release in default and jcc32 layouts, one pinned
CPU. Local times are diagnostic only. The experiment expires by
2026-12-22 11:36 UTC. Bound local development to 12 CPU-hours for builds
and measurements, up to 40 distinct screen arms per layout and 32 timed
sweeps per arm. Bound any physical work to 7,200 cumulative seconds under
the usual separate frozen, reviewed, green queue and signal gates. No
default, release, scanner or factorial-session edits.

* Keep `par-fused,worker-kernel-stack,atlas-magic-avx2` throughout. Match
  v5's six SHA-pinned files, each once. Never count the x4 repeats as
  different observations. Validate complete bytes against libbzip2, no
  stream fallback, checked per-block CRC and block identities. Any mismatch
  voids the comparison. Keep the existing compact front, `BadOrigPtr`,
  output pool and retry/error contract. No change to unsafe code.
* Instrument scratch copies only. Start in `decode_owned`'s take callback
  after MTF and pointer validation, include the real pool take and stop
  on return. Measure fixed base, S* (RBS), all combinations of R, B, S
  and P, and individual same-state extensions to S* (fused seal/wire,
  XMM spelling, literal-prefix spelling and v6c). Include distinct
  alternatives for the other routes. Do not award a win for another
  binary executing the same body. Verify the actual route separately.
* Pair by build, original file, block and round. Warm, then use 12
  balanced forward/reverse shuffled sweeps (seed 3853). Sum costs across
  original blocks, weighting by their time. Report the optimistic minimum
  of per-block medians and also choose on even sweeps and price on odd
  ones, and conversely. The latter estimates repeatability of the screen.
  Measure the cost of reading counts and branching separately on the same
  blocks and deduct it. No projection to parallel wall time.
* Advance if even one layout has a repeatable net saving of at least 0.5%
  of Wikidata downstream time vs S*, or 1% on either vulnerable guard
  with a credible way to retain S*. Otherwise test a cheaper decision or
  a distinct same-state consumer if the optimistic ceiling warrants it.
  Never stop because a local breadth forecast misses. A failed rule with
  a positive ceiling does not establish absence of headroom.
* For rule design, hold out every third source window (zero-based indices
  2, 5, 8, 11) on Wikidata and original block indices 2 modulo 3 elsewhere.
  Single-block files stay intact. Compute the ceiling separately. Fit
  without held rows, freeze before evaluating held predictions, stress
  with leave-one-file-out. Start with the row and record counts and
  alphabet already available. Charge any additional scan. No identity,
  hash, saved index, file, timing, CPU-model or address based decision.
  Statistics may select a correct implementation, never prove validity.
* The full 10-thread comparison, if earned, needs its own rule, margin,
  decision criteria and exact pins frozen before the i9 run. It must pay
  every cost on `pooled::par_fused::decode_into_with_stats`, verify the
  six corpora, exercise corrupt input and compare both matched controls
  in both builds. This cannot speak for fresh-buffer `decode_parallel`
  or change 0.5.35 qualification.

## What reaches the cut

`pooled::find_blocks` chooses M while constructing the candidate list.
`par_fused::decode_candidate` reads compact symbols and calls `decode_owned`.
`takes_runs_compact` has **already** selected one of two different states.

1. Capped records, row counts, n and primary row. The number of records
   includes CAP=127 splits. Exact thin counts require merging adjacent
   pieces and walking the records or waiting until Pass 1. R must switch
   Pass 1's edge coordinate together with its consuming constructor.
   B and P share the narrow elimination loop (BP selects H33). F changes
   seal/wire, X and literal-prefix alter spelling, S applies in
   `PageSettlement` only. Open admission, caps, short cycles and clean
   rebuilds are real work. On refusal, Segmented fills the LF table,
   walks backwards and runs ordinary in-place RLE1/CRC. The old Cells,
   LazyCells and W12 consumers also accept these records. A plain backward
   walk, direct out-of-place expansion or a checked clean CRC pass can use
   the same state. Forced test kernels are outside normal admission.
2. The column front leaves L, n and its histogram. Segmented can invert in
   place followed by `finish`. Plain can consume this column. R/B/S/P
   cannot run here. Cooperative checkpoints, split records and MTF-fold
   require a different front. No arm manufactures missing state for free.

The full-decode decision must preserve fallback. The screen may price
alternative total inversions to delimit room, independently of which
are sensible to ship.

## A second ceiling for the sparse refusal, before timing

The census alone puts every pattern block below the 1/64 record gate.
A different consumer may be necessary here. The [packet
census](../../../docs/journal/2026-11-09-packet-census.md) found long
packets specifically on periodic data. [Run
GCD](../../../frontier/atlas/products/2026-12-02-run-gcd-quotient.md)
did not give a whole-block quotient. The [affine
repeat](../../../frontier/atlas/products/2026-12-02-affine-repeat-absorption.md)
algebra allows translated repetitions without a whole-block quotient.
Test the *primary orbit* only. We need neither global composition nor an
assumption that a short cycle tiles the block.

On training rows with records and 64r < n, use the full, supplied row
permutation to measure how many unit steps can be replaced with certified
copies. At most 64 maximal L runs, look ahead up to 32 steps, allow at most
1,024 non-copied steps and stop at exactly n bytes. Each step's admissible
shifts preserve its L run. Intersect those intervals over a prefix. If the
displacement of the prefix and its next multiples belong to that interval,
those copies emit the same bytes in order, with that same displacement.
Require at least 95% rows covered by copies and at most 1,024 single steps
on a training guard to justify implementing a paid attempt. This is a
structural ceiling. It buys no time in the first screen. Charge merging,
search, any abandonment and exact fallback in any paid attempt. Keep the
same cost and sweep limits. No held-out predictions until the rule freeze.

## Training checkpoint, 12:17 UTC

At 26306b006 the screen staged all 58 executables. Source review caught
an alias before the jcc32 readback. Below `bwt::MIN_SEGMENTED` (65,536),
Segmented calls `walk_back` itself. The preliminary default runs estimate
of +7.35% saving picked between two versions of staged expansion with
that same walk. Withdraw it. Retain the ordinary Segmented spelling
regardless of measured time and exclude count-only refusals by legacy
Cells. The corrected net split estimate is −1.81% on runs. Pattern
(+6.81%) still earns a paid attempt. Default Wikidata training is +7.66%
optimistic but +0.37% across sweeps, with switching base/S* alone at
−1.88%. Text is +28.82%, principally out-of-place RLE1 after cap
refusal. These percentages are savings of local downstream time only.

### Additional lever for growing output

The single runs block grows from 63,372 to 2,500,444 bytes. It is both
below the segment/recycling cutoff and above the in-place shift limit.
Even the first screen's staged alternative grows its output progressively.
The current `rle::unrle_in_place` already calculates length and peak
shift, then discards them on the large-growth path. Price this next
intervention against the fixed controls and ordinary staged expansion.

* First supply only the final size on the training block and charge the
  actual allocation, Segmented inversion, ordinary `unrle` and CRC. An
  optimistic saving of at least 1% vs S* in either layout earns a paid
  calculation. The supplied length must never enter the decoder.
* Paid candidates use `rle::plan` and either the existing `unrle` or
  direct placement from the plan with tiled CRC. No unbounded reservation
  from a run-density guess. Select the simpler implementation within 1%
  of the best across layouts. Prefer staged or stock when no calculation
  helps. Repeat on independent generated high-expansion blocks to probe
  generalisation beyond the single runs block.
* Use the same ordering, pinned CPU and paired timing method. Use eight
  additional sweeps for these short diagnostic comparisons, followed by
  twelve new sweeps for the integrated rule against both controls.
  Every change stays under the original ceilings.

The first four of eight growth sweeps range from 0.74 to 6.67 ms per
block and disagree even between controls on the same Segmented walk.
Keep the measurements. In sweeps 4–7 include 24 independent long-run
blocks of equal final length, changing alphabet, run length and seed.
Report the original eight pooled by arm and the sum of the 24 new
per-block medians separately. A 1% saving on either set in either
layout earns a paid trial on the synthetic set only. Do not spend the
integrated comparison's remaining twelve control sweeps on tuning.

### Bounded reservation, last diagnostic before rule selection

On the 24 generated blocks the supplied-size arm saved 26.7% and 19.8%
vs S* (default and jcc32). Computing the length with `rle::plan` cost
that advantage. The sized / tiled ratios are 1.0002 / 0.9946 and
1.0409 / 1.0518. Choose neither. Test a cheaper bound on the same 24
synthetic inputs with twelve shifted forward/reverse sweeps, the last
permitted on these inputs (4 + 8 + 12). Every five RLE1 bytes can yield
at most 259 bytes. Below MIN_SEGMENTED, reserving this worst-case size
plus SIMD headroom fits below the existing 4 MiB pool limit. Apply it
only after observing a large expansion token in the first 256 bytes,
as an allocation hint within the consumer. No match means ordinary
out-of-place expansion. The length and validation still come entirely
from the normal decoder. Advance if it beats the measured staged arm
on the sum of short-block medians across layouts. Otherwise keep
ordinary staging. Count density and admission alone select the consumer.

## Reproduction

Use the repository root, a full source history with the two source pins
below, the pinned Rust toolchain, Python 3.11+, GNU objdump and a free
Linux CPU (here logical CPU 1). Produce the standard Wikidata fixture per
`bench/wikidata.py`. Locally I fetched the pinned windows and used
`research/permutation-constructor-probes/band-bipartite-f1a/data/build_corpus_v7.py`
with libbzip2. The five other compressed files live in the repository.
All six compressed hashes must match v5. Leave Python assertions enabled.

Read back the committed data without rebuilding or using the workstation:

```sh
P=research/composition-probes/post-mtf-dispatch
pin=2a8961ca5d2b7d048f633b2a1a71f76ca517542b
python3 -B "$P/oracle.py" "$P/screen" --split train
python3 -B "$P/integrated.py" score "$pin" "$P/paired" | cmp - "$P/paired/report.json"
python3 -B "$P/summarize.py" | cmp - "$P/findings.tsv"
python3 -B "$P/summarize.py" --growth
just validate-bench-post-mtf-dispatch-i9
```

For a new diagnostic replication, keep the new records separate from
the original grids. The screen builds from `d22f44bb18ea848585a7be6b99039d8076167fc2`.
The integrated scorer uses the **original** training grid to fit each
leave-one-file-out rule. Do not train on a new held prediction.

```sh
work=$(mktemp -d)
python3 -B "$P/screen.py" build "$work/raw"
python3 -B "$P/codegen.py" "$work/raw" "$work/audit.json"
python3 -B "$P/screen.py" measure "$work/raw" --cpu 1 --result "$work/grid"
python3 -B "$P/oracle.py" "$work/grid" --split train
python3 -B "$P/extra.py" "$work/raw" "$work/growth-1.json"
python3 -B "$P/extra.py" "$work/raw" "$work/growth-2.json" --second
python3 -B "$P/extra.py" "$work/raw" "$work/growth-paid.json" --paid
python3 -B "$P/extra.py" "$work/raw" "$work/growth-bounded.json" --bounded
python3 -B "$P/integrated.py" measure "$pin" "$work/paired" --work "$work/final" --cpu 1
python3 -B "$P/integrated.py" score "$pin" "$work/paired"
python3 -B "$P/parity.py" "$work/parity" "$work/parity.json"
python3 -B "$P/i9/validate.py" --live
```

The parity harness instruments entry to streaming recovery in private
copies, including on errors. It compares delivery, return value and the
fact of recovery with the pre-change controls. The actual clocks use
uninstrumented copies. A live validation exercises the six clocks and
corpus digests locally without requesting a run. After normal queue and
signal admission, verify the archived bundle digest, extract it and use
`python3 -B "$P/i9/score.py" "$attempt" --pin "$ready_head"` on the directory
with its complete batch series. The ready head identifies the reviewed
registration and the source pin identifies its frozen implementation.
