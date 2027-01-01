# What wider admission costs

The primary evidence for the location of the i9 knee is the archived stock
scaling sweep (archive.py, archive.txt, original runs and meta under
bench/competitors/2026-12-31-stream-*-0.5.42). Its 19.6 MB periodic stream
is a third size. At 2 / 4 / 6 / 10 threads it gets 1.333 / 1.410 / 1.390 /
1.315 GB/s. Median process CPU grows from 28.3 to 73.7 ms, peak RSS from
24.38 to 51.41 MiB. In contrast Wikidata rises from 1.767 to 5.370 GB/s on
224 to 234 ms CPU. Text still gains from four to ten threads (0.684 to 0.802).
This is a change in the whole production plan, not a fixed-kernel experiment.

## Isolated block sweep

Raw vm/sweep.jsonl contains both orders over 1, 2, 3, 4, 6, 9 decoder
owners. Each row's blocks are [owner, job, start ns, end ns, compressed
span hint in bits, Segmented table rows, decoded bytes]. See sweep.py
and vm/sweep.txt for all 60 cells and p90. The table below gives the
two-run means for widths 2 / 4 / 9. Decimal GB/s and MB, binary MiB.

| shape | output GB/s | mean ms/block | private MiB | logical MB per sweep cell |
|---|---|---|---|---:|
| 44 periodic | .234 / .198 / .086 | 7.46 / 16.87 / 83.22 | 12.17 / 24.21 / 53.67 | 431.2 |
| six periodic, repeated six times | .228 / .160 / .058 | 6.60 / 19.52 / 126.37 | 12.14 / 24.03 / 52.69 | 323.4 |
| level 1, period five | .156 / .198 / .107 | .59 / 1.20 / 5.14 | 1.60 / 3.18 / 7.05 | 50.6 |
| first Wikidata window | .216 / .333 / .239 | 7.63 / 5.01 / 13.75 | 3.99 / 5.67 / 10.97 | 59.4 |
| periodic / window / periodic | .218 / .325 / .230 | 1.63 / 2.76 / 8.62 | 4.47 / 8.36 / 17.16 | 110.0 |
| text | .061 / .068 / .030 | 30.72 / 52.31 / 211.15 | 14.96 / 28.69 / 49.38 | 76.9 |
| records | .035 / .025 / .029 | 43.38 / 117.03 / 211.74 | 13.59 / 28.42 / 58.14 | 132.0 |
| random | .027 / .028 / .026 | 48.89 / 89.95 / 191.82 | 13.50 / 26.45 / 58.42 | 110.0 |

The measured span contains decode_candidate including its output allocation
and CRC. Mean active service equals summed spans divided by wall, including
descheduling. On 44 blocks it is 1.95 / 3.76 / 8.05 for those widths.
Input and jobs are prepared, workers started, then a barrier releases them.
One consumer copies every output through a 64 KiB buffer in completion order.
The probe does not measure ordered streaming, input, startup or end-to-end
performance. Each job has a block CRC check. The reader comparison separately
checks whole-output hashes and lengths.

Private scratch is the change in live requested heap bytes when all workers
drop their WorkerDec at a barrier after the last delivery. The threads
remain alive. This excludes stacks, allocator slack, transient peaks, input,
consumer, free output and shared shelf. For the 44 blocks, add 1.72 / 2.58 /
4.72 MiB of cached symbol and queue buffers and 2.74 / 4.56 / 9.12 MiB in
the output pool. A fixed owner bound avoids spreading the retained tables
across every thread. It cannot force scratch from earlier wide jobs to vanish.

The traffic ledger counts one u32 table write and one walk read per measured
fallback row plus output production, consumer read and copy write. It excludes
Open internals, extra visits, RLE staging, allocation, headers, cache line
effects and hashing. This is algorithmic volume, **not measured DRAM**.
For 44 blocks it stays at 313.6 MB of links and 117.6 MB of delivery. The
logical rate falls 2.58 / 2.18 / 0.95 GB/s. In the first Wikidata window
only 0.007 MB of links were counted. The historical pool-concurrency-sweep
findings on actual i9 IMC counters go from 0.800 GB at 3.05 active decoders
to 2.685 GB at 7.10, with waiting and different supplied stages confounding
the comparison. Do not transfer those bytes to this reader.

The VM exposes five CPUs, four CPU equivalents of quota, and no CPU/IMC
PMU. Six and nine are oversubscribed. Compiler jobs were paused during
the sweep. The early one-call instrumentation check under build load is
in vm/probe-smoke.txt, outside the sweep. This small diagnostic cannot rank
close widths. Four is the pre-data compromise from the table budget and
i9 scaling. Two is faster here on the full-size periodic blocks but loses
on smaller periodic blocks and mixed shapes. The cutoff selects all 44
and all six spans, all 24 smaller ones, no text, records or random spans,
and none of the 15 short fragments in the 37-block first Wikidata window.
The mixed 85-job input groups 50 spans at whole-file indexing. A streaming
seam can split such groups. Repeating one-block files in the kernel probe
creates artificial concurrency, whereas the public path has just one block.

## Correctness checks

The seven composed tests include error and prefix parity, dense false
markers, late source failure, blocking Drop and mixed short/long runs.
All passed. The wider native unit subset passed 28, ignored the optional
x4 test and failed the_policy_here. Its unchanged topology assertion at
d7bb84749 assumes the affinity count cannot exceed Rust's quota-adjusted
parallelism. Here that is 5 versus 4. It passed with taskset -c 0-3.
See vm/native-plan.txt and vm/four-cpus.txt. No assertion was removed.
Unit builds used CARGO_PROFILE_TEST_OPT_LEVEL=0, CARGO_PROFILE_TEST_DEBUG=0,
CARGO_PROFILE_TEST_CODEGEN_UNITS=64 and cargo test --locked --offline --lib
stream_composed::tests. The same binary ran read::tests:: and
parallel::plan_tests:: with two test threads. cargo fmt --all -- --check,
cargo check --offline --locked --lib --no-default-features and cargo clippy
--offline --locked --lib -- -D warnings passed.

The release library was also linked to boundaries.sh and check.sh.
The focused check made 126 comparisons to BzReader::new, 96 malformed,
all matching the bytes up to failure, error kind and diagnostic. It asserts
the composed path was selected and exercises one, three, four, five, six,
seven, twelve and seventeen short streams, damage at the beginning, middle
and end, truncation, and inserts long random blocks on either side. The
differential driver interleaves read, fill_buf/consume and read_to_end.
Seeds 71 (120 s), 72 and 73 (75 s each, same command with the first two
arguments replaced) ran 118 cases, all selecting the new route. Ten dropped
early. Of the other 108, 98 matched exactly and ten had a failing source.
The latter ten discrepancies are shown individually in vm/differential-*.txt.
Six returned more bytes before BrokenPipe and four reported earlier data
corruption instead. The comparator accepts prefix-compatible differences
only when the source has an injected failure. No mismatch occurred with a
working source. The source-error caveat from #4233 remains, so this is not
a claim of identical failure timing or precedence. There were no hangs.

As a further check on selection, the 431-line block inventory in #4233
(wikidata_blocks.tsv, excluding the header) has 197 compressed lengths
below 4096 bits and no more than two consecutive. This bound uses actual
block lengths. A longer span hint can only break such runs on the validated
index. A speculative false marker would still be subject to ordered repair.

## A, four owners, eliminated on VM

vm/paired.jsonl contains eight diagnostics then 216 within-layout pairs,
including all orders and both budgets. All hashes and lengths match.
Six paired log-ratio rounds per cell, with layouts averaged within round.
At 4T Wikidata wall D/J was 1.024/1.222, pooled 1.119 [0.844, 1.483].
Both point estimates miss. x4 improved to 0.839 [0.750, 0.939].
Text wall was 1.135 [1.003, 1.284] and last byte 1.219 [1.049, 1.416],
both outside the screen. The long periodic input trended worse at
1.206 [0.953, 1.527] on 1.201 times the CPU. The short one gave
0.930 [0.532, 1.627]. No resolved 2T losses. See vm/gates.txt for
the unrounded decision and vm/paired.txt for every cell. Do not infer
equivalence from wide intervals.

All A children reported 58,264 KiB. Hashing the entire x4 input before
forking inflated the inherited high-water floor. Do not use these values
as child memory. A side observer started partway through the run,
recording /proc/<pid>/status VmHWM every 10 ms after exec (sample.py,
vm/observed.jsonl). It saw 414 children from index 23 onward. hwm.py
checks commands against the corresponding raw rows and retains only
complete pairs. These are lower bounds. For the long periodic case
the median rose 33.21 to 35.25 MiB at 4T. All four owners were still
eligible. See vm/hwm.txt. No repetitions to replace these readings.

## Same-job service and concurrent link volume

overlap.py joins jobs to width one by compressed input digest, order and
job ordinal, verifying span, table rows and output size. On the 44 blocks
the median of per-job service ratios to serial rises from 1.23 at two
owners to 3.04 at four and 14.09 at nine. A second calculation attributes
four bytes per measured fallback row to the entire job service interval.
Summing overlapping intervals gives average concurrent link volumes of
6.67 / 12.82 / 27.54 MiB, peaks 6.87 / 13.73 / 30.90 MiB. The level-1
periodic job peaks at 0.76 / 1.53 / 3.43 MiB. Text has nearly the same
peak as the long pattern at four owners, but lower logical bytes per
second and slightly better throughput at four than at two. The compressed
span condition distinguishes the amount of front-end work per table.

This is an overlap proxy. Links are not touched uniformly throughout a
service interval. The measure omits other tables, including Open, and
does not count retained idle allocations. It estimates neither misses
nor bus transfers. See vm/overlap.txt. Job medians weight tiny fragments
as much as full blocks. They do not predict aggregate throughput.

## B checks before the paired screen

The same lint and test settings as A, with taskset -c 0-3 on the unit
tests. The three filters together passed 37 tests. The optional x4
check passed separately with MIBZ2_X4_CORPUS=corpora/wikidata-x4.bz2,
838,800,784 identical output bytes, 932 programs accepted. B also passed
735 comparisons with the sequential oracle (579 malformed). These cover
levels 1, 4, 5, 6, 7 and 9 and mixed groups. See vm-b/boundaries.txt.
The updated comparison at review-copy.json passed synthetic validation
at cec35b804bc9283d28b9c2c8d97d296fd6d18a8de094acd75025da32046725b4.
The draft is outside bench/cooperative and cannot dispatch a run.

check-b.sh against B in the default release layout ran 109 / 61 / 56 cases
with seeds 71 / 72 / 73. All 226 selected the new route. 18 exercised
early drop. Of the 208 drained readers, 189 matched the shipped parallel
oracle exactly. The other 19 all had failing sources, with prefix-compatible
output. Fourteen delivered a longer prefix before the same BrokenPipe and
five diagnosed earlier invalid data before reaching BrokenPipe. See all
19 differences in vm-b/differential-*.txt. No failure with a working source,
including damaged input. This checks the original reader contract with
the same caveat as A. It does not establish identical I/O-error precedence.
No timeout or hang. A and B differential counts differ because seeds have
time budgets, not fixed case counts.

## B, VM screen cleared with significant uncertainty

All 876 lengths and hashes matched. The first eight rows are dispatch
diagnostics, the next four are x1 warmups. The 432 remaining pairs cover
both thread budgets and both layouts on every file in twelve balanced
rounds. No trimming. Ratios below one favour B. Intervals are 95% on the
mean of twelve within-round D/J averages of paired log ratios. CPU is
total process time. Peak resident memory is the median of child peaks.
See vm-b/paired.txt for maxima, last-byte and 2T detail, vm-b/gates.txt
for the decision, and vm-b/provenance.txt for binary hashes and flags.

| input | 4T D / J wall | pooled 4T wall [95%] | CPU | peak MiB stock → B | 2T wall |
|---|---|---|---:|---|---:|
| Wikidata | .853 / .876 | .864 [.752, .993] | .996 | 30.42 → 25.31 | .925 |
| x4 | .935 / .908 | .921 [.866, .981] | 1.020 | 40.00 → 32.73 | 1.007 |
| text | 1.196 / 1.199 | 1.197 [.982, 1.460] | 1.272 | 35.10 → 38.68 | 1.037 |
| runs | .768 / .819 | .793 [.558, 1.127] | 1.009 | 12.00 → 12.00* | .997 |
| six periodic | .935 / 1.021 | .977 [.778, 1.227] | .783 | 25.95 → 19.25 | 1.024 |
| 44 periodic | .965 / .769 | .861 [.741, 1.001] | .581 | 32.68 → 20.60 | .955 |
| records | .861 / 1.310 | 1.062 [.861, 1.309] | 1.095 | 26.05 → 25.52 | .981 |
| random | 1.285 / 1.068 | 1.172 [.905, 1.516] | 1.175 | 22.37 → 22.63 | 1.072 |
| onebyte | .706 / .824 | .763 [.560, 1.039] | .797 | 15.68 → 12.86 | 1.277 |

*Streaming SHA256 kept the launcher floor to about 12 MiB. It still
masks runs. The supplemental observer saw 868/876 processes. All missing
pairs were runs. For that file /proc high-water medians were 8.23 → 8.36
MiB at 4T. All 24 long-pattern pairs were captured, 33.03 → 20.86 MiB.
The child peak maxima for the long pattern were 33.72 → 20.95 MiB.

Both primary layouts gained and the x4 result corroborates them. Relative
to the VM forecast, x1 and long periodic point estimates were better,
x4 and short periodic within range. Long-pattern CPU is .581 [.520, .649].
The wall interval narrowly crosses one, so the sign of the saving is
unresolved. The short case has a J point loss. The large change in CPU
and scratch without a resolved periodic time loss is the reason to
consider B. A and B were separate comparisons to stock, not paired
against one another. They do not separate the two changes in B.

The largest challenge is text. It missed the forecast in both layouts.
Its last byte was 1.205 [.986, 1.474], CPU 1.272 [1.063, 1.522] and peak
maximum 36.50 → 40.61 MiB. CPU increased beyond noise. Both wall and
last-byte intervals include one. Random and records have adverse point
estimates too. At 2T all wall intervals include one, including onebyte
[.936, 1.742] on a path unchanged by design. Do not read these intervals
as evidence of equivalence. The primary interval is close to one and the
large dispersion makes the risk material. See CHECKPOINT.md. Do not
switch estimators or repeat the comparison to resolve these cells.

The native check on this quota takes the fallback. The single forced
oversubscribed D diagnostic on the long pattern shows only main and one
worker charged to B, versus main and nine workers for B on Wikidata.
These are selection checks only. Four-thread machine overrides apply
to all screen cells in both arms, never to the proposed physical run.
There is no i9 verdict here. Independent scrutiny of the text risk,
I/O semantics and the full comparison is still required.
