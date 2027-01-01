# Paid screen • 0.5.42

**The gain is conditional on ownership.** Giving back an output after
consuming it removes first writes to new anonymous pages on later calls.
That clears the single-caller time target on Wikidata. A caller keeping
the old value cannot get this gain. The release already offers most of
it through a sequential reader. No fresh-buffer speedup is established.

[Original decisions](PLAN.md) · [prices](PREDICTIONS.md) ·
[operation account](ACCOUNT.md) · [build and replay](README.md)

## Primary and transfer

Elapsed-time ratios against release decode, smaller is faster. Default
and JCC32 layouts use the same inputs, flags per layout and placement
across arms. One independent process per arm per pair. Intervals are 95%
paired percentile bootstrap, not machine-transfer intervals. Each
later-call observation is the mean of the last three calls. Batch time
sums all four, starting empty. Disposal is separate as in the archived
clock. No discarded rows. [Raw primary](results/primary.csv) and
[scorer output](results/primary.txt), 12 process pairs per layout.

| Arm | Layout | First | Later [95%] | Four calls [95%] | Including frees | Later / reader |
|---|---|---:|---|---|---:|---:|
| S, returned Vec | D | 0.823 | 0.781 [0.714, 0.848] | 0.789 [0.689, 0.870] | 0.776 | 0.976 |
| S | J | 1.029 | 0.779 [0.708, 0.863] | 0.838 [0.772, 0.911] | 0.823 | 0.985 |
| F, also settle in walk | D | 0.775 | 0.727 [0.673, 0.782] | 0.740 [0.651, 0.826] | 0.729 | 0.908 |
| F | J | 1.109 | 0.846 [0.755, 0.945] | 0.907 [0.817, 1.002] | 0.892 | 1.070 |
| Released reader | D | 0.863 | 0.801 [0.734, 0.894] | 0.816 [0.727, 0.920] | 0.801 | 1 |
| Released reader | J | 1.200 | 0.791 [0.714, 0.869] | 0.888 [0.829, 0.947] | 0.873 | 1 |

The median later call in D was 661 ms for release, 504 S, 481 F and
556 reader. In J it was 624, 527, 557 and 511 ms. These medians are not
the paired estimates. S's first call is literally the production path
in the patched build. Its spread across layouts, and even the difference
from F's identical first path, caution against using small point estimates
on this host. F/S later was 0.931 [0.833, 1.029] and 1.087 [0.974, 1.205].
The expected incremental fusion gain did not replicate.

The median whole four-call process had 212,546–212,547 minor faults in
release and 58,343–58,344 with S, about three output footprints saved.
Process system CPU ratios were 0.283 and 0.293. These include startup,
the hash and disposal. S median peak RSS was 218.8 MiB in each layout
against 218.6 for release. F was about 218 MiB. The cold, same-code
control, faults, process times and no extra CPUs all matter here.

**S passes both primary timing criteria. F passes later but fails batch
in J. Neither passes the speed case for a new API against the reader.**
BzReader::new(...).read_to_end on a cleared Vec also writes directly.
Its public error type is io::Error and successful earlier blocks can be
visible after an error. Treat it as a performance comparator. The
prototypes own the result and return the exact typed Error without
exposing partial bytes.

[Two independent 12 MiB windows](results/distinct.txt) from another
dump, 122.4 and 119.7 MB outputs, alternated with starting order reversed
on odd pairs. Eight pairs per layout. [Transfer rows](results/transfer.csv)
and [scores](results/transfer.txt).

| Arm | Layout | Later [95%] | Four calls [95%] | Later / reader [95%] |
|---|---|---|---|---|
| S | D | 0.722 [0.608, 0.861] | 0.785 [0.690, 0.901] | 0.965 [0.780, 1.138] |
| S | J | 0.810 [0.709, 0.917] | 0.856 [0.770, 0.958] | 0.986 [0.833, 1.161] |
| F | D | 0.739 [0.623, 0.855] | 0.796 [0.682, 0.909] | 0.987 [0.929, 1.041] |
| F | J | 0.832 [0.724, 0.950] | 0.848 [0.769, 0.936] | 1.012 [0.894, 1.164] |

Both later and batch clear the speed criterion there. The D gains were
larger than forecast. The reader advantage remains unresolved. Under
[mixed ownership histories](results/mix.txt), same-size reordered x1
members give S later 0.818/0.708, whereas half, full, r20, random,
reversed full and half give 1.033/0.755. The sequence pays to shrink
and regrow, and three pairs leave wide intervals. This is not a general
22% benefit for arbitrarily changing files.

## Worker and ratio guards

These [parallel trials](results/parallel.txt) use decode_parallel as
their control, including parallel(1), which is **not** the profiled
single caller. Five pairs, three calls, fixed requested CPU affinity.
The release uses helper threads within that affinity. S reuses storage
on calls 2–3 and copies in the caller, removing the fresh assembly's
copiers. Timing here includes that schedule change.

| Requested | Later D [95%] | Later J [95%] | Three calls D / J |
|---:|---|---|---|
| 1 | 0.748 [0.663, 0.860] | 0.831 [0.765, 0.932] | 0.886 / 0.882 |
| 2 | 0.624 [0.392, 0.920] | 0.675 [0.535, 0.852] | 0.749 / 0.732 |
| 3 | 0.583 [0.389, 0.875] | 0.901 [0.720, 1.087] | 0.683 / 1.007 |
| 4 | 0.697 [0.529, 0.961] | 0.736 [0.582, 0.926] | 0.801 / 0.788 |

Larger gains than predicted on this VM do not justify parallel adoption.
[High requests](results/high.txt) bypass the trial after dropping the
spent allocation. At 10 requests later D/J is 0.762/1.333, at 20 it is
1.147/0.910. The 10 J and 20 D points trigger the slowdown guard. These
compare three pairs under four-CPU oversubscription, with different code
layout and previous-result drop inside the fallback timer versus outside
the baseline timer. Even charging all frees gives 1.234 for 10 J. Fault
ratios are within 1% of unity. **No clearance for high workers.** No i9
direct-path execution, forced dispatch, or modification to C4 or streaming.

[All breadth cells and intervals](results/breadth.txt), three pairs.
Expansion is decoded bytes divided by **inverted** bytes, not by compressed
input. Random and Wikidata are both near unity with very different runs.
At 0.8 every five inverted bytes give four. At 51 each yields 255.

| File | Expansion | S later D / J | F later D / J |
|---|---:|---:|---:|
| Pinned text ×4 | 1.196 | 0.701 / 0.814 | 1.713 / 0.621 |
| Random | 1.000 | 1.067 / 0.979 | 1.066 / 1.112 |
| r4 | 0.800 | 0.991 / 1.321 | 0.791 / 1.480 |
| r20 | 4.000 | 0.736 / 1.032 | 0.712 / 0.629 |
| r255 | 51.000 | 0.719 / 0.762 | 0.760 / 0.786 |
| 48 MiB single byte | 51.000 | 0.257 / 0.234 | 0.298 / 0.311 |

Random D and r4 J fail S's later slowdown screen. F also flags text D
and both random layouts. Parallel breadth has losses including random
4 J (1.457). The tables preserve cold and batch losses too. Such noisy
three-pair estimates flag risk, not reliable attribution of each loss.
The [census](results/census.log) gives r4 7,864,320 runs with no literals.
A separate size plan can be expensive there, motivating the bounded
[second composition](NEXT.md).

## Low-memory and integrity checks

[Limit results](results/limit.csv) with [stderr](results/limit.err)
and [additional arena controls](results/positive.csv) with
[stderr](results/positive.err) are exit and exactness checks only.
At 272 MiB address space both single-caller sequences passed in both
layouts for baseline, S and F. Under 640 MiB with two requests the
baseline failed both sequences in both layouts, S failed repeated x1
but passed half/full/half. At four under 768 MiB both failed both
sequences in both layouts. At ten under 1536 MiB both passed. The
release can require a 379,357,856-byte epoch reservation even for x1.
With two glibc arenas and 768 MiB both parallel counts passed. For
wiki/text/r255/wiki at 288 MiB sequential, release failed both layouts
and both variants passed. The four-request 768 MiB sequence passed.
These are specific environments and cases, not a general OOM guarantee.

[Byte and error checks](results/verify.txt) compare output slices to
independently decompressed bytes, including with a spent Vec one byte
too short. There were 158 structured/truncation cases and 4,096 seeded
bit mutations (3,871 errors and 225 successes). Each mutation compares
S and F to the reference path in the same binary, including the full
typed error, block and bit. Every 127th also compares the parallel
result. See verify.rs for the precise coverage. In contrast, paid
timings check every result's length and hash across processes with the
unmodified release. Timing hashes are not a substitute for byte equality.

## Capacity guard that changes the decision

The limit comparisons above start empty. They cannot test all shapes
of incoming storage. [Directed prediction](TAIL.md) and
[default](results/tail.txt), [JCC32](results/tail-J.txt) and
[reader](results/tail-reader.txt) outputs. Each child decodes the
same 48-member input. The recycled capacity is exactly the decoded
length, 33,623,520 bytes. All unconstrained outputs are exact.

| Route | Returned capacity, unlimited | Under 64 MiB address space |
|---|---:|---|
| Release decode | 44,823,616 | exact |
| Released reader with this Vec | 67,247,040 | aborted |
| S and F | 67,247,040 | aborted |
| R | 33,623,520 | exact, capacity 55,189,029 |

**S and F fail the memory rule in both layouts.** The scanner is fine.
Expansion early in a block consumes the headroom. When the AVX2 loop
hands a contracting tail to unrle_scalar, reserve uses the remaining
*input* count. It can double the entire Vec for a few excess bytes,
even with a correct plan. At exactly twice the length, the final shrink
guard is inactive, and a shrink afterwards could never cure an abort.
The reader also exposes this risk on the release with an arbitrary Vec.
This falsifies the intended growth property in the original description.

The [repair](tail.patch) asks for n + 96 on an exact plan. The scalar
suffix has at most 479 inverted bytes, hence at most 95 bytes of net
contraction. If the full worst-case bound fits, any prefix's maximum
expansion plus the remaining input fits too. The scalar-only path starts
at zero and the NEON tail is shorter. No kernel changes. The patch
addresses this cause of growth only. It can request more space even
for an exactly fitting result.

## Separate R trial

[R prices](NEXT.md) preceded [the patch](R.patch). Same S switch on
a distinct build, [all rows](results/R.csv) and [scores](results/R.txt).
Eight fresh pairs per layout on x1. Three pairs per extra input.
This trial re-runs controls. Never pool these with the original screen.

| Layout | First | Later vs decode [95%] | Four calls [95%] | Later R/S [95%] | Later R/reader [95%] |
|---|---:|---|---|---|---|
| D | 1.072 | 0.698 [0.574, 0.838] | 0.774 [0.656, 0.913] | 0.998 [0.850, 1.185] | 1.035 [0.920, 1.171] |
| J | 1.102 | 0.922 [0.745, 1.134] | 0.983 [0.849, 1.142] | 1.078 [0.867, 1.294] | 1.142 [1.031, 1.271] |

**R fails later, batch and reader criteria.** J misses the 0.96–1.03
R/S forecast. In this separate repeat S/base itself is 0.700 and
0.855 later, with J upper 1.003. Memory effects reproduce more closely
than speed ratios. R has 28% as many process minor faults as release
in both layouts. Median peak RSS is 219.7 vs 218.6 MiB. Reserved capacity
after reuse increases from 230,402,048 to 255,420,196 bytes on x1.
Smaller RSS differences conceal real address-space costs.

The predicted r4 gain over S changes sign across layouts (0.905 and
1.092). R/base on J flags text 1.118, r4 1.349 and r20 1.307. No
slowdown flags on D. See the complete cells for wide intervals.
The [verification](results/verify-R.txt) includes the two independent
dump windows, the same 158 structured and truncation cases and 4,096
mutations. R passed all the [272 MiB](results/Rlimit.csv) and
[288 MiB](results/Rarena.csv) trials. The release failed in both
288 MiB controls again. Those successes do not test all later scratch
allocations under a speculative reservation.

### Address space after successful speculation

[Pressure sweep](results/pressure.txt), [generator](pressure.py),
[driver](pressure.rs). Decode a 16,774,750-byte result from three
members. Vary RLIMIT_AS from 48 to 72 MiB inclusive in one MiB steps.
Each process starts with either no storage (release) or the exact
output size. Python constructs the input and oracle. Each successful
child checks every result byte with a 32 KiB window.

| Layout | Release failures | S failures | R failures | Failing R limits in MiB |
|---|---:|---:|---:|---|
| D | 0/25 | 0/25 | 13/25 | 58–67 and 70–72 |
| J | 0/25 | 0/25 | 14/25 | 58–67 and 69–72 |

All unlimited controls pass. **R fails the memory rule.** It can
succeed at a lower limit which refuses the speculation, yet fail at
a higher one that accepts it. The [trace at 60 MiB](results/pressure-RD.log)
shows the output mapping growing from 16,777,216 to 46,592,000 bytes.
Then another mapping cannot grow from 3,600,384 to 7,196,672 bytes.
The fresh mapping attempt fails too. The [release](results/pressure-baseD.log)
and [S](results/pressure-reuseD.log) both grow that second mapping
successfully. [Statuses](results/pressure-trace.txt). This separates
reservation pressure from resident memory. A successful try_reserve_exact
can still starve the next block. Neither a later shrink nor a fallible
fallback on the initial request solves it.

### Did R remove the intended writes?

The [counts](results/Rcount.txt) come from a separate instrumented copy.
On the first x1 decode, 232 resize calls extend scratch by 170,095,304
bytes. On each recycled call the same count extends it by **904,956**
bytes, down 99.47%. This confirms the intended change in initialized
lengths. It does not measure DRAM traffic. R's first recycled call
succeeds on 28 speculative reservations, then does none on the next two.
No exact tail plans run on x1. On r4, by contrast, the shrink policy
trims output to 31,457,280 bytes each time. R issues 25, 40, then 40
successful speculative reservations, despite no change in output size.
These timings overlap the library tests and are diagnostic only.

The timings in R.csv ended at 11:41:16 UTC, before the count, pressure
sweep and full pinned library check. The short directed tail tests
during R used CPU 4 while x1 timing used CPU 2. All comparisons here
are sensitive to shared-host noise. No timing rows were dropped
on the basis of pair order, warmup or run speed.

## Follow-up checks, outside the timing study

* The [unmodified library tests on the S/F build](results/lib.txt)
  gave 408 passes, 7 ignored, one failure in
  parallel::plan_tests::the_policy_here. Its assertion compares five
  visible physical CPUs against Rust's quota-limited parallelism of
  four. With affinity 1–4 the [whole suite](results/lib4.txt) passed
  409 tests with 7 ignored. No source, assertion or test filter changed.
* With [96 extra bytes on the exact plan](tail.patch), S and F both
  [pass the 64 MiB case](results/tail-fixed.txt) at 37,826,460 bytes
  of returned capacity. This uses the normal growth increment, so a
  96-byte allowance can actually reserve several MiB. The repaired S
  passed the [25 pressure limits](results/pressure-fixed.txt). Adding
  the same allowance to R still failed 13 of 25. The two mechanisms
  are independent.
* Default layout only for these repaired variants, [source digests](results/tail.sha256).
  Both [S/F with allowance](results/verify-TD.txt) and
  [R with allowance](results/verify-RTD.txt) pass full byte comparisons
  on 11 inputs, 158 structured and truncation cases, 4,096 mutations
  and shrink and bypass checks. No paired performance inference for
  these builds. There is no general proof of identical OOM outcomes.

## Final matrix and data check

[Supplementary parallel(1)](results/one.txt) completes the six-file
1–4 request grid in both layouts, in addition to plain decode.
The later >5% flags are random D 1.137 and r4 J 1.091. Repeated
large expansions did better, e.g. r20 0.469/0.486 and r255 0.579/0.514.
Three pairs per cell. Keep the intervals and first-call controls.

The [compact table](results/summary.txt) starts with the three-pass
additional census, distinct from the eight-pass training replay, then
shows the timing ratios. The [integrity check](results/integrity.txt)
covers 1,014 process records across 12 CSV suites. The 3,392 rows
include failed-process markers. Successful calls agree on length and
hash by input. The 18 aborted processes in these CSVs are confined to
address-space controls. The additional directed failures in tail and
pressure logs are separate and remain disqualifying.
