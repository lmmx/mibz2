# Independent check of the segmented tour

12 December 2026. [Prospective test](PLAN.md) · [Independent inverse
design I](https://github.com/lmmx/mibz2/blob/12d5507aaeedc349670b2d10fdbaa901b0cfa8a0/research/inverse-floor/PLAN.md)
· [Order and placement control](../injections/PROFILE.md)

**There is a reproducible writer saving in the serial driver and
encouraging evidence at three workers on this Xeon VM.** The 11% scale
does not transfer consistently. The cheapest writer in that experiment
orders all the original words. A new construction needs to compete
against that point. No i9 result here.

## Serial, x1

Run the other researcher's actual six cells on their revision
12d5507aae, using their unchanged build script with rustc 1.99.1.
Same entropy scanner, same Run path, same Open h=16 construction and
the same dense decoding of the lap, CRC and fold. This serial research
driver admits **all** 431 blocks to construction without a cap, uses
out-of-place RLE1 and clocks every stage boundary. It is different from
the pooled decoder. On the validating repetition it checks all bytes
against libbzip2. On every repetition it checks block and stream CRCs,
length and fold. Both reruns agree on the [admission counts](original15.log).

Here and below all ratios are medians of paired ratios, smaller is better.
For the serial table the writer is the sum of order, trim and produce.
Other is total less that sum, including any interference on those phases.
Each saving column is a median of within-round differences in ms. Medians
need not add. Negative savings are regressions.

| Mode 1 / mode 0 at 16 | Wall | Rounds faster | Writer | Writer saving | Other saving |
|---|---:|---:|---:|---:|---:|
| [Published](https://github.com/lmmx/mibz2/blob/12d5507aaeedc349670b2d10fdbaa901b0cfa8a0/research/inverse-floor/paid.tsv) | 0.8906 | 5/5 | 0.8413 | 23.56 | 25.40 |
| [Five](original5.tsv) | 0.9412 | 4/5 | 0.8083 | 25.25 | −3.56 |
| [Fifteen](original15.tsv) | 0.9404 | 13/15 | 0.7965 | 27.26 | −2.41 |

[Ratios and ranges](serial.txt). In the 15-round copy, median wall of
h=16 mode 2 with the trimmed sheet was 1.0075 times mode 0 by paired
ratios. At h=8 the direct result was 0.9600 of its own control and
1.1122 of h=16 mode 0. The winning mechanism at h=16 is already
interesting without a new payload representation. Stage differences
outside the writer in the original five rounds are substantial and
do not reappear consistently.

## Full pool, x4

[Adapter](adapt.py). Extract both original method bodies verbatim, compile
as a child of the actual archived kernel with a small adapter to its
fields. The same archived production src is present at e5275876c83a
and 12d5507aae. No production edits. Original lane admission, n≥65536,
unchanged scan, MTF, Open constructor, in-place RLE1 finish, both CRCs,
lend, ordered u64 fold. Refusal including any incomplete circuit falls
back to the ordinary walk after restoration of all overwritten entries.
Maximum assigned lengths are bounded by the constructor. Every step lies
on a disjoint path from a distinct temporary anchor to the next such
anchor. The saved entry supplies the first step. A self-loop on the
temporary sentinel traps every overshoot. Reading 32 steps before checking
therefore cannot duplicate valid words. Reject failure to find one
m-visit cycle on the anchors and failure to produce n bytes.

The other researcher's rule takes 96 segments with eight simultaneous
walks, 32 steps before a boundary test and one growing buffer per segment.
Our earlier [comparison](../injections/PROFILE.md) used 16 segments,
four simultaneous walks, tests every four steps, a single strided
array, and a different draining rule. Their performance difference
does not isolate one of those choices.

[Diagnostic](adoption.csv) on x1 takes all 233 large blocks with
26,567,581 actual visits and 30,749,440 lane advances including
sentinels and inactive lanes. The largest live ID payload is 463,200
bytes. Across the workers, peak observed simultaneous capacity of the
96 buffers **at one worker** was 1,912,320 bytes in this run. This can
vary with scheduling and history. It excludes the 96 Vec headers,
other arrays and all existing kernel structures. It is much larger
than the original slab allowance. It is a concrete liability on a
different cache hierarchy and this is a research adapter.

[Checks](cert.txt) with **every** release arm verify each x1 file against
libbzip2 and every x4 block against its exact bytes and boundaries, no
pool fallback, 1,724 blocks and 838,800,784 bytes each time. [Generated
and damaged files](altered.txt) give the same result or displayed error.
This is not a general robustness proof.

[Timing protocol](parallel.py) and [raw observations](parallel.csv).
One warmup round and groups of four shuffled, balanced rounds as in
the earlier cross. Fresh processes, workers plus ordered reader, first
four available CPUs, Xeon Platinum 8573C, quota four CPUs. Generic
= rustc 1.99.1 -C opt-level=3 -C codegen-units=1. Skylake adds
-C target-cpu=skylake to both crate and driver on both sides. These
are compiler settings on the **same VM**. Program wall times only the
pooled decoding and fold. [Child CPU](parallel.txt) additionally
includes process setup.

| Workers | Flags | Open ms | Tour ms | Paired wall | Range | Below 1 | Paired CPU |
|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | Generic | 2038.75 | 1863.32 | 0.8843 | 0.713–0.968 | 8/8 | 0.8941 |
| 1 | Skylake | 2012.06 | 1849.90 | 0.9343 | 0.607–0.998 | 8/8 | 0.9401 |
| 3 | Generic | 866.77 | 794.96 | 0.9091 | 0.619–1.020 | 15/16 | 0.9108 |
| 3 | Skylake | 851.70 | 781.75 | 0.9285 | 0.891–1.099 | 15/16 | 0.9211 |
| 9 | Generic | 786.37 | 757.18 | 0.9632 | 0.767–1.094 | 5/8 | 0.9249 |
| 9 | Skylake | 782.97 | 729.24 | 0.9092 | 0.870–1.013 | 7/8 | 0.9100 |

At three workers, only the generic build narrowly meets the prospective
0.91 scale test. The observed direction is considerably more stable
than the size of the improvement. The nine-worker comparison is
oversubscribed. These results give a new control for local experiments,
not a prediction of how many ms the i9 can save.

## Recheck

Use absolute paths for the archived tree w and data from the earlier
[fixture replay](../diagonal/replay.sh). Run in this directory, on a
CPU supporting the Skylake flags. The unmodified tour's public method
taking our private adapter can give a Rust visibility warning.

~~~sh
bash build.sh "$w" serial
bzip2 -dc "$data/wiki.bz2" > "$w/gold"
for j in 5 15
do
  "$w/target/paid" "$data/wiki.bz2" "$w/gold" "$j" > "$w/original$j.tsv"
  python3 "$w/research/inverse-floor/paid.py" "$w/original$j.tsv"
done
python3 serial.py "$w/original5.tsv" "$w/original15.tsv" "$w/research/inverse-floor/paid.tsv"
bash build.sh "$w"
python3 audit.py "$w" "$data"
bash certify.sh "$w" "$data" open tour open_sk tour_sk
python3 ../diagonal/robust.py "$w"/{open,open_sk,tour,tour_sk}
python3 parallel.py "$w" "$data" > "$w/parallel.csv"
python3 parallel.py "$w/parallel.csv"
~~~

[Cross with the diagonal substitution](COMBINATION.md) in a separate
four-way test. The joint change took 0.893 of Open at three workers.
