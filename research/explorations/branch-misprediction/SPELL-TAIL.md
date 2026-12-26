# Which branch does a long return take?

23 December 2026. Readback and exact structural counts. No decoder change.

## The recovered i9 comparison

[readback.py](readback.py) checks the final receipt, SHA-256, plan at its
execution head, 28 sample cells and exactness before reproducing
[the grid](results/confirmation.txt). The frozen [rule](../../../bench/cooperative/bench-branch-misprediction-i9.json)
compares with V6, P6 and T5. It asks for a ratio at most 0.96 in both
builds with matching cycle direction and lower misses or BadSpec. I read
"cycles ratio tracks the wall gain" as requiring the same direction. The
recipe specifies no tolerance for the magnitudes. These are isolated
kernel measurements on 233 Open blocks, 15 rounds per build.

| arm | default wall | jcc32 wall | default cycles | jcc32 cycles | disposition |
|---|---:|---:|---:|---:|---|
| BM8 / V6 | .9357 | .9080 | .9373 | .9091 | confirms |
| BM11 / V6 | .9132 | .8985 | .9223 | .9057 | confirms |
| BM13 / V6 | .9334 | .9289 | .9383 | .9365 | confirms |
| PB6 / P6 | .9355 | .9167 | .9708 | .8249 | confirms |
| PB8 / P6 | .9213 | .9138 | 1.0312 | .8471 | cycle disagreement |
| TB6 / T5 | .9451 | .9813 | .9425 | .9794 | marginal |
| TB7 / T5 | .9688 | .9767 | .9693 | .9606 | marginal |
| TB8 / T5 | .9465 | .9829 | .9277 | .9819 | marginal |

All eight reduce absolute hardware branch misses in both builds. The
archive contains paired medians vs V6 but only vs P0/T0 for spelling.
The latter entries divide wall medians. For PB6 even dividing the
largest archived PB6/P0 by the smallest P6/P0 gives .9450/.9279. The
corresponding ranges for T do not resolve every paired comparison,
so these entries cannot support promotion on a paired criterion.

The [journal](../../../docs/journal/2026-12-19-branch-misprediction.md)
asks separately for both BadSpec and misses to fall, with a paired
median at most .96 in both builds. BM11 and PB6 clear both rules.
BM8 adds 1.30 and 0.43 points of BadSpec, BM13 adds 0.07 default.
PB8 clears the journal rule (upper paired bounds .9314 and .9243)
but fails the cycle check. Classify T as unresolved. This distinction
keeps the archived rules intact.

Production has moved since this run. [The worker stack](../../../docs/journal/2026-12-19-worker-kernel-stack.md)
took the PB6 copy mechanism. [Atlas](../../../docs/journal/2026-12-20-atlas-hill-climb.md)
screened BM8 on V6b, and [0.5.35](https://github.com/lmmx/mibz2/pull/3858)
shipped BM8 and the inline worker speller route by route. Direct
decode_parallel retains its deferred Program route. BM11 and BM13 both
contain BM8. Their median times against the now relevant BM8 on the old
kernel were 16.977/17.397 and 17.348/17.397 ms default, 16.631/16.797
and 17.186/16.797 ms jcc32. Neither supports another production port on
that incremental comparison. Keep their frozen V6 verdicts. The
remaining engineering question is whether the combined empty-word
test in BM11 saves anything *over shipped BM8* in context. The smaller
jcc32 difference is 0.166 ms per original pass before composition.

## A finite difference of thick windows

Let S contain the retained rows, T its complement, and P the LF
permutation. Include the marked singleton if it lies in a thick run.
Let H(k) count x such that x, Px, …, P^(k−1)x are all in T, so H(0)=n.
Let L(k) count x in S whose first-return word has length strictly above k.
Then

    H(k) = H(k+1) + L(k).

Take the unique predecessor of each surviving window. A thick
predecessor extends it. A retained predecessor starts a return whose
next k steps are thick. Thus L(0)=m, L(1) is the nonliteral count
and L(16) is exactly the raw LONG count. The decrease of L gives
H(k+1) + k L(k) ≤ H(1) = n−m. Equivalently each complete return of
length w contributes max(w−k,0) windows to H(k). Cycles missing S
contribute their full size at every k and cancel in the difference.

[SpellTail.lean](SpellTail.lean) proves the split on any finite
permutation using LeanBwt.returnWord, the budget by monotonicity and
the active-prefix instance on actual WordIET.wordAt after
LeanBwt.elimToWidth. This last theorem uses Cost.lean's representation
result. The arbitrary-S theorem is what applies to the Open cut.
A single-cycle walk visits every retained row once. For multiple
cycles the identity counts the population of all retained rows. To
describe one periodic read, restrict to the marked cycle and account
for the real repeat/truncation path. Never multiply every row's count
by a repetition factor. The Rust checks below validate the connection
to the implementation. Lean does not establish the Rust refinement.

Counterexample at thin limit 1. Primitive texts 011022 and 012021
give columns 211020 and 122010, mark zero, ordered run widths
1,2,1,1,1 and symbol counts 2,2,2. Return lengths are respectively
1,1,1,3 and 1,1,2,2, so L(2) is one and zero. The occupancy of
successive thick rows matters even given the entire run width sequence.

## Paying for the count

1. Before induction, merge capped records, prefix-sum 256 counts and
   split at the mark as in src/open.rs. Store the s thick triples
   (a,b,f) describing x ↦ f+x−a on [a,b). Sort their LF images. The
   gaps are P(S), with at most s+1 intervals. At depth d intersect the
   current intervals with T, sum lengths and translate each intersection
   by its own triple. The survivors are the d-th interior rows, with
   total length L(d). Distinct positions in a return have different
   depths. Over all d there are at most n−m nonempty fragments because
   each contains a distinct thick row. There is no need to form the
   induced permutation or any return words.
2. [tails.rs](tails.rs) charges searches and nonempty intersections
   through d=16. Storage is 12s bytes for triples, 8s for sorted images,
   8 bytes per interval in each of two frontiers plus capacities and
   counters. Each search costs O(log(s+1)) comparisons plus the
   intersection scan. The fragment bound gives worst-case O(n) scratch.
   Sorting costs O(s log s), and the two scans of the capped input are
   extra unless fused with pass 1. This is an offline oracle.
3. Once wiring bands exist, consecutive end differences give their
   multiplicities. Summing multiplicity × f(length) is exactly an
   all-edge sum for any f (Lean bandCount). The checker stores one
   usize per dictionary code and validates against the independent
   sweep. A fused implementation can fold a fixed number of observables
   per band in registers without a histogram. When interval_rle edits an
   edge, subtract the old contribution and add the new one once per
   revert entry. This avoids an entire diagnostic pass over m codes.
   It still costs length decoding, comparisons and additions on each
   band and correction. The existing speller requires no selector.
4. A length w over 64 takes floor((w−1)/64) loop trips and one tail
   in copy_long_avx2_bl64. The 128 variant bypasses that loop only for
   65..128. For those widths both variants copy the same four 32-byte
   chunks at offsets 0,32,w−64,w−32. The two while tests become one
   threshold test. Above 128 every word gains one test. Hence the
   change in source decisions is **2 L(128) − L(64)** (Lean test_balance).
   The sign is a structural test for this exact operation count. An
   optimiser may peel the loop and hardware may predict the branches.
   This sign does not predict branch misses or elapsed time on its own.

## Three totals for LONG

The [census](census.py) uses the cost-map scanner and the independent
all-edge sweep helper. [The verifier](validate.py) runs 9,414 small
checks against lean_verify (binary through length 10 and ternary through
6, limits 1, 2, 3, with its unmarked cut). It then joins the
[per-block observations](tails.tsv) to the archived cost map. Full
[results](results/survival.txt) include the route splits. E means L(1).
The H16 column sums the contribution from return words only, excluding
any cycles missing S. P denotes post-edit Program counts.

* On the original 233 Open blocks, 827,858 bands replace 26,567,581
  diagnostic row visits (32.1× fewer records). L(16) = **1,708,133**.
  L(16), L(32), L(64) and H(16) + 16 L(16) match
  [the sweep](../../cost-map/results/param-sweep-blocks.tsv) block by
  block. The independent thick-interval algorithm reproduces both E and
  L(16). It also matches on all 95 Open blocks from the distinct sample.
* 11,465 edit corrections lower L(16) by 82 to **1,708,051**. All
  five [Program buckets](results/spell_census.txt) agree. The Rust
  checker verifies each adjusted tail against the full edited table.
* [The tour census](../../cost-map/results/block-costs.tsv) has
  **1,707,792**. [The instrumentation](../../cost-map/patch_wt.py)
  misses the inner checked suffix in spell_evac_u16_no_settle.
  A LONG can consume enough bytes to invalidate the remaining chunk's
  worst-case inline headroom. Subsequent checked LONGs in that chunk
  use a separate call site. Replaying the marked walk from its
  recorded evacuation boundary recovers exactly 341 on 30 blocks
  and matches every individual discrepancy. This concerns a diagnostic
  counter. There is no evidence here of lost decoder output.

## Why the harder blocks differ

The original ×1 is the payload repeated by ×4. The four distinct
windows are consecutive 32-block samples in zero-based block order.
The shared 10T eligibility test partitions them as follows.

| first block or input | Open | other | Open decoded bytes | L(16) | 64 trips | 128 minus 64 tests |
|---|---:|---:|---:|---:|---:|---:|
| original | 233 | 198 | 209691304 | 1708133 | 1755817 | +136075 |
| 0 | 17 | 15 | 15299827 | 161378 | 60805 | −4770 |
| 1100 | 18 | 14 | 16199376 | 171886 | 65176 | +227 |
| 2200 | 28 | 4 | 25199890 | 309936 | 78914 | −6806 |
| 3400 | 32 | 0 | 28800000 | 340311 | 86240 | −7959 |

Open retained rows per decoded byte rise from .12670 to .22304.
Literal returns alone rise from .10336 to .17113, about 70% of the
increase. LONGs per decoded byte rise from .00815 to .01150 even
though their share of retained rows drops from 6.43% to 5.16%.
The 64-byte loop trips fall 59%, from .00837 to .00341 per decoded
byte. More calls and fewer loop iterations can coexist. Even the
test balance has mixed sign among the distinct windows. Text (8),
runs (1), pattern (6), records (3) and random (3) all bypass Open.
An Open-only selector after routing would add no work to those paths.
This is a structural check of the five guards, with no timing result.

## Can we use this during decode?

Use the existing [planner](../../cost-map/plan.py) and its historical
10t_par_fused baseline throughout. The following sensitivities price
the ×1 work and project its effect on ×4 wall time.

* At 3.65 ns per miss, one avoided miss per bypassed loop, ignoring
  all other effects, gives 0.959 core-ms or 0.399 ms off ×4. Even the
  first 16 levels cost 2,156,258 intersections at 7.4 ns, adding
  15.956 core-ms or 6.638 ms on ×4 before the 2,575,836 searches,
  sorting, scans or allocation. Reject this selector.
* Choose 128 only where 2 P128 < P64. This saves 15,442 source
  decisions over 64 on 26/233 original blocks and 21,464 on 81/95
  distinct. Charge an extra hot read of eight bytes per band and
  twenty per edit (revert tuple and new edge) at .006 ns per byte.
  One avoided miss per **net test** leaves 0.01525 core-ms on ×1
  after 0.04111 ms of reads, or 0.00634 ms off ×4. Only .0182 ns
  per band or edit remains for dictionary access, arithmetic and
  dispatch. The distinct sample has 0.05221 core-ms left. Fusing
  the tally could avoid the read but still requires those operations.
  Keep the weighted count for diagnostics only.
* These miss assumptions are scenarios, neither bounds nor fitted
  predictors. In the default i9 build PB8 actually recorded 30,743
  fewer misses than PB6 despite the extra tests. Overriding only the
  planner's original long_spells count with the raw value changes
  projected ×4 time by +0.00149 ms. This small correction does not
  justify revising archived measurements.

## Reproduction

At master 0164e72d0a7fc7e0924d649e4dd2917b80239f30 plus this
directory, use Python 3.12, Rust 1.99.1 and the pinned Lean 4.37.1
toolchain with its mathlib dependencies. Run the first four commands
below for readback, tests and proof. The remaining commands regenerate
the TSV with lbzip2 and the bench-data snapshot
21f17ee6f953542e4b5af5fb3642739f47c90245. Here the original corpus was
reassembled directly from the window bits to avoid redundant validation
in the windows example. Both compressed inputs matched their catalog
SHA-256. The commands below give the standard builders.

```sh
d=research/explorations/branch-misprediction
git fetch origin evidence:refs/remotes/origin/evidence bench-data:refs/remotes/origin/bench-data
python3 "$d"/readback.py && python3 "$d"/validate.py
(cd research/lean-bwt && lake build LeanBwt.Cost && lake env lean ../explorations/branch-misprediction/SpellTail.lean)
mkdir -p target/probe
git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 prefix windows | tar -xf - -C target/probe
cargo build --locked --release --features trace --example windows --example cut
python3 bench/wikidata_distinct.py build bench/wikidata-distinct.json target/probe/prefix/wikidata-20261214 target/release/examples/cut target/probe/distinct.bz2
python3 bench/wikidata.py build bench/wikidata.json target/probe/windows/wikidata-20261019 target/release/examples/windows target/probe/x1.bz2
python3 "$d"/census.py && python3 "$d"/validate.py
```
