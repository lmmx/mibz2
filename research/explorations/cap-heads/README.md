# What a run record can say before the marked row is found

Open retains **0.224918 rows per decoded byte** on the 2,936 Open blocks
in the distinct Wikidata prefix and **0.126699** on the 233 Open blocks
in one copy of the benchmark. An additive identity attributes 0.058016
of the difference to more physical records and 0.039594 to extra rows
inside thin runs. Changes in continuation and thick counts explain the
remaining 0.000608 to rounding. Position of the primary row is immaterial
at that scale. It can still flip the admission decision for one block.

[CapHeads.lean](CapHeads.lean) proves the following calculation and
[TourBound.lean](TourBound.lean) connects it to the existing readout theorem.
The [experiment](PROTOCOL.md) stopped at a **0.212%** shared-model
gross wall opportunity for x4 even if the entire separate cap scan
disappeared for free. No production changes or timing result.

## Count the first record, ignore the rest

Let R be the number of physical records and C the number of continuation
records. A maximal run of width w occupies ceil(w / 127) records. Every
continuation is preceded by a width-127 record of the same byte. Under
the producer guarantee in [runs.rs](../../../src/runs.rs), testing for
a change in byte tells us whether the record begins a run. If this
guarantee is unavailable, use the original predicate. For instance two
adjacent records of widths 1 and 2 with the same byte violate this
assumption, and counting only the first would lose two rows.

Each head contributes its width to M if its width is at most 16, otherwise
one to S. This follows because min(w, 127) and w are on the same side
of 16 and are equal on the thin side. Discard *all* continuations,
including short tails. A 143-row run contributes a head of width 127
and a tail of width 16. Counting the latter as thin would invent 16
retained rows. The proof uses tagged records, with the correspondence
of tags to adjacent bytes as its explicit input contract.

Let E be the sum of w − 1 over thin runs. Then
`M + S = R − C + E` by `balance`. The primary row adds a single
retained row exactly when it hits a thick run. Denote that bit by H.
An interior hit also splits one thick strip in two, encoded by bit I.
Thus the marked totals in [Open](../../../src/open.rs) satisfy

    m = R − C + E − S + H
    strips = S + I          with 0 ≤ I ≤ H ≤ 1.

The proof `mark_bound` works on every width list. Under the hypotheses
of `tourLength_eq_totalWidth_of_singleCycle` in
[Cost.lean](../../lean-bwt/LeanBwt/Cost.lean) and an IET of marked
width m, `reads_from_records` bounds the readout transitions between M
and M + 1. This last step assumes the represented retained permutation,
positive word lengths and a single cycle. It does not prove a Rust
implementation, an inverse on arbitrary cycles, or a cache property.

## Two exact decisions

Only consider blocks paying [within_cap](../../../src/open.rs). Keep
the existing admission and validity checks. Both variants require the
trusted producer and otherwise delegate immediately.

* **A, heads.** For cap (U,V), admit when M < U and S < V, reject
  when M > U or S > V, and use the original check in the remaining
  cases. The `gate_exact` theorem proves the answer. A lane needs only
  its own record and its left neighbour. This avoids coalescing,
  maintaining a running position and finding the primary row on decided
  inputs. The scan of R records remains.
* **B, widths.** Count every record as a head. Both sums can only grow.
  Admit on strict slack in both and delegate in every other case
  (`raw_accept`). This removes the neighbour comparison at the cost of
  additional full or partial replays.

Why keep the equality fallback? [witness.py](witness.py) constructs
two single-cycle columns by enumerating three-symbol assignments, checks
a BWT round trip, and finds these ordered runs at primary index 5.

| Widths | Labels | m | Result |
|---|---|---:|---|
| 1 1 1 1 1 7 37 1 | 2 0 1 2 1 0 1 0 | 13 | pass |
| 1 1 1 1 1 37 1 7 | 1 0 1 0 2 1 2 0 | 14 | fail |

Both have n = 50, R = 8, the same multiset of *labelled* runs and the
same cap U = floor(0.27 × 50) = 13. Only the second primary lies in
the thick run. These are witnesses for the predicate on BWT columns.
[heads.rs](heads.rs) checks both against the actual Rust predicate
and 17,190 boundary combinations, including tails and interior marks.

## Where the extra rows occur

[records.tsv](records.tsv) contains all 3,984 blocks. The denominator
below is decoded output of Open blocks only. The four distinct windows
are consecutive disjoint 883-block slices of the pinned 256 MiB prefix.
These samples do not establish coverage across the entire dump.

| Blocks | Open | Other | R/byte | E/byte | m/byte | Separate checks |
|---|---:|---:|---:|---:|---:|---:|
| Benchmark, one copy | 233 | 198 | .07783 | .05809 | .12670 | 5 |
| Distinct 0–882 | 716 | 167 | .13501 | .09647 | .22303 | 147 |
| Distinct 883–1765 | 673 | 210 | .13818 | .10235 | .23198 | 148 |
| Distinct 1766–2648 | 731 | 152 | .13073 | .09548 | .21729 | 61 |
| Distinct 2649–3531 | 816 | 67 | .13926 | .09688 | .22759 | 58 |

Notice the last two windows. Higher R per Open byte in the last
window coexists with fewer cap scans. Admission depends on the
*distribution* of per-block ratios. The 10T path checks dense limits
in construction from 0.10 to below 0.15 records per row. Only
[0.15, 0.21) pays a separate scan. The shared census field
`within_cap_records` includes both kinds for its route oracle.
Treating it as prior work on all dense blocks would charge **4,044,053**
instead of **737,585** records per benchmark copy and **354,637,247**
instead of **57,863,963** on distinct. [summary.txt](summary.txt)
reports these as `lazy` and `prescan`. For non-Open blocks, m and
S describe hypothetical retention on run records only. A column route
has no run-record inputs and contributes zero such counts.

All 424 separate checks matched Rust. A needed zero fallbacks. B needed
38, including 33 of 414 on distinct, all four on text and the only one
on runs. Random, pattern and records paid neither scan. Text's original
early exit examined 414,773 of 675,679 records. B would pay its own
reduction and still do all the original work there. This flags guard
risk. No corpus identity enters either decision.

## Charge the decision

Use one [planner](../../cost-map/plan.py) with the default
`10t_par_fused` machine prices. The shared prescan estimate is
0.7 × 1.0846 = 0.75922 ns per **examined** record. Applying that
price also to successful Open scans is a sensitivity analysis.
It does not establish the time of an individual Rust call.
Let P be the actual number of records examined originally, F the
original records examined again on fallbacks, R the full records
and b the number of checked blocks. Charge A for 4R − 2b logical
bytes read, R − b neighbour comparisons and R width tests. B reads
2R logical bytes and makes R width tests. Both require two masked
sums over R, one trust check per block, the cap comparisons, branch
costs and all fallback work. The reference uses constant extra space.

At the planner's illustrative hot-read price of 0.006 ns/byte, the
*entire* remaining budget in ns is `0.75922(P − F) − 0.006 bytes_read`.
For A this leaves 0.73522 ns per record on x4 and 0.73417 on distinct.
For B the respective limits are 0.74722 and 0.68342. This includes
all missing compute, reduction, control and residency costs. Logical
load volume can change with compiler reuse. No separate calibrated price
exists for this reduction. No speedup follows from fitting inside the
read budget alone.

Even erasing the check reduces x4 predicted wall only from 110.040
to 109.807 ms through `IdeaSpec.extra_ms_x1`. This single operation
has no composed discount. The primary 1% screen fails. Distinct would
remove at most 43.93 model CPU-ms of that term over all 3,532 blocks,
without translating it into a measured wall result. A reason to revisit
the decision would be a producer *already computing* these sums for
another use. A new independent scan has little primary headroom.

## Reproduce

Use master 0164e72d0a7fc7e0924d649e4dd2917b80239f30 plus this directory.
The probe source at 1579b47ad05d8dabf601c83920fad45e444b5aed generated
the raw table. The summary additionally checks E against independent
thin-run histograms. The pinned prior [#3872](https://github.com/lmmx/mibz2/pull/3872)
supplies the distinct output lengths and reference validation only.
No machine timings were collected. With lbzip2 on PATH and the
repository's pinned Rust 1.99.1 and Lean 4.37.1, from the root run

```sh
git fetch origin bench-data:refs/remotes/origin/bench-data
git fetch origin ecaa416b42f140911c8e5e1849ad7215b77502ec
mkdir -p target/inputs corpora
git archive origin/bench-data windows prefix | tar xf - -C target/inputs
cargo build --release --locked --example windows --example cut
python3 bench/wikidata.py build bench/wikidata.json target/inputs/windows/wikidata-20261019 target/release/examples/windows corpora/wikidata.bz2
python3 bench/wikidata_distinct.py build bench/wikidata-distinct.json target/inputs/prefix/wikidata-20261214 target/release/examples/cut corpora/wikidata-distinct.bz2
(cd research/lean-bwt && lake build LeanBwt.Cost)
cd research/explorations/cap-heads
python3 verify.py
python3 witness.py
python3 run.py > /tmp/heads.tsv
cmp records.tsv /tmp/heads.tsv
python3 summarize.py | diff -u summary.txt -
```

The [verification harness](../../cost-map/lean_verify.py) supplies
the small reference cases and auxiliary unmarked counts for 41 Lean
equalities. The [shared census](../../cost-map/census_corpora.py)
supplies the scanner, the guardrail fixtures and the counted reference.
The scratch copy exposes the original predicate for direct comparison.
