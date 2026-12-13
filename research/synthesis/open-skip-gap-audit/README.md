# Audit of the 12:21 skipped-visit reuse estimator

Claim: grothendieckian-synthesis--open-skip-gap-audit

## Frozen question and budget (10 December 2026, before audit runs)

Source: `4bdc83fcd77be130e06ac7697fcd1c28f59d10ee:docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/retained_skip_gap.cpp`.
The published 96.5% near-source statistic weights the first source rank's age by
all visits in its jump. Does this equal individual source-rank age at the jump?
If not, is there a directional bound? Which implications about cache lines and
private L2 follow without a real cache trace?

One source-level audit and instrumented replay at anchors 1 and 16 over the
existing 12 Wikidata windows, up to 20 CPU minutes and one hour of investigation.
If canonical input is unavailable, retain executable synthetic witnesses and
explicitly leave the corpus result unknown. No physical timing, production edit,
new workstation run, or duplication of the held T115 lane simulation.

Freeze the original publication/jump decisions. At every jump enumerate its
skipped destination ranks `u`, check `vt[u-1] >= 0`, and compare individual
`tick-vt[u-1]` with the original `tick-vt[x-1]`. Check the proposed identity
`vt[u-1] == vt[x-1] + j` for zero-based visit j. Emit both histograms and count
threshold crossings. The decision is exact estimator equality/inequality, not
speed. Keep the historical source and its results unchanged.

For packed u32 edges, separately demonstrate source/destination cache-line
boundary exceptions and counterexamples to treating visit count as distinct-line
reuse or other-core warmth. These are structural witnesses, not measured miss
rates. Actual addresses and schedule remain T115's question.

## Results (append-only readback)

**Estimator differs, with a proved conservative direction for near-source age.**
Every original skip count reproduces. All source-clock assertions passed on
233 blocks, 209,697,662 pre-RLE1 bytes, for both anchor settings. The twelve input
SHA-256 values match `bench/wikidata.json`; windows came from bench-data
`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`. Audit registration and first executable:
`70403548a47d6fec0f018b3fc108796e31c008f5`. Raw output: [results.txt](results.txt).

| anchors | skipped visits | original age <4096 | individual age <4096 | far-to-near reclassifications |
|---|---:|---:|---:|---:|
| 1 | 4,122,201 | 64.331143% | 64.667346% | 13,859 |
| 16 | 2,738,852 | 96.514014% | 96.870441% | 9,762 |

The change is +0.336203 and +0.356427 percentage points respectively. Individual
ages differ on 3,761,422 and 2,548,930 visits, but most differences do not cross the
4096 threshold. No near-to-far reclassification is possible under the identity
below. Therefore correcting this estimator does **not** rescue a large far-source
share inside the historical 16 text-barrier model. Its far share among skipped
visits falls from 3.485986% to 3.129559%. These remain age counts, not miss counts.
The audit preserves the original historical result rather than rewriting it.

### Why the direction is exact

For a certificate of d visits starting at source rank s, let its source walk
start at clock a and let t be the clock at the destination jump. The historical
clock advances only for actual fallback visits, not jumps. Publication requires
an uninterrupted run of walked source visits: `haveRun` is cleared after every
jump and barriers reset the run. Hence source visit j was walked at a+j. The
strip condition implies the corresponding destination rank is source rank+1
at every interior visit. The audited identity is

```
vt[destination_j - 1] = vt[destination_0 - 1] + j
individual_age_j = t - a - j
original_age_j   = t - a
```

The original histogram assigns the largest age to all d visits. For any threshold
h, `original_age < h` implies `individual_age_j < h`; the original near fraction
is a lower bound and its far fraction is an upper bound **for this source-rank
age at the common jump clock**. The replay checks the source-rank identity,
nonnegative source timestamps and positive bounded ages for every skipped visit.
A two-visit witness t-a=4096 gives individual ages 4096 and 4095, both labelled
4096 by the old estimator.

This clock is not an unskipped baseline replay. Inserting hypothetical destination
visits would advance the clock; inserting earlier skipped visits would also alter
the history between source and destination. Neither histogram measures that
counterfactual. The earliest source access also need not be the most recent
access to its *line*, even in the actual compressed execution.

### What this cannot establish about costly visits

1. **Rank adjacency is conditional line sharing.** For packed u32 edges and base
   address B, the line is `floor((B+4*r)/64)`. Ranks s and s+1 share a line except
   at a boundary; for B aligned to 64 bytes, s=15 and destination=16 are a concrete
   counterexample. One of sixteen possible u32-aligned base offsets crosses for
   each adjacent pair. Do not assume a uniform rank distribution or claim a 1/16
   observed rate; record the actual allocation address, including its low bits.
2. **Visits are not distinct intervening lines.** A stream of 5000 distinct packed
   u32 ranks 0..4999 introduces only 313 lines. A previously resident different
   edge line could survive that stream in an otherwise empty, fully associative
   4096-line L2 model despite an age over 4096. Conversely word lengths, inline
   words, slabs, output, certificates and other data can evict a line during
   fewer than 4096 edge visits. Set conflicts and prefetch also matter. Neither
   histogram proves that the far class is costly or the near class is cheap.
3. **Warmth belongs to a physical core.** Another core's access does not populate
   the destination core's private L2. The shipped `src/open/lanes.rs` runs its four
   software lanes inside one `Walk::run::<4>` on one worker thread, so same-worker
   lanes share that thread's physical-core history while it remains on that core.
   They are not four cores. Distinct workers or migration require different
   histories. This is not a claim that a modelled history equals a PMU result.
4. **The historical segmentation is approximate.** The source places barriers at
   first retained *text* positions after k*n/16 and clears publication there.
   Production anchors are `(mark + floor(k*m/16)) % m` in retained-rank space;
   lanes refill in `start` after tagged hits. The historical 16-anchor percentage
   is not a measured Open four-lane cache statistic or a cross-segment ceiling.

The reusable result is the exact age-bound identity and a pinned replay that
separates its limited conclusion from cache conclusions. The live T115
`open-lockstep-line-reuse` investigation owns actual anchors, publication timing,
actual packed addresses, line boundaries and distinct-line histories on the
proper destination physical core; its all/eligible-skipped, same/cross-segment
split remains needed. T113 still needs matched physical evidence with certificate
probes, publication and fix-up costs charged separately. This audit licenses no
production change and claims zero measured milliseconds saved.

## Reproduction

From the repository root, with g++ and Python 3 available:

```sh
git fetch origin bench-data:refs/remotes/origin/bench-data
git archive origin/bench-data windows | tar -x
python3 research/synthesis/open-skip-gap-audit/audit.py windows/wikidata-20261019/w*.bin
```

The script extracts the historical source at its immutable pin, asserts each
instrumentation marker occurs once, adds observations only, builds under
`target/open-skip-gap-audit`, and retains all original byte, landing and position
checks. Calling it without windows runs the structural witnesses only. No CI,
performance or production code is changed. After the full replay, the distinct-line
witness was strengthened to 5000 **distinct ranks** packed into 313 lines, so it
respects a permutation's unique visits; the instrumentation and verdict did not
change. The include header's pin is recorded by `manifest.json`.
