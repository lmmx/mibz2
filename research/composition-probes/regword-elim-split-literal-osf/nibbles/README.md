# A dictionary address that also ends a literal run

## 2026-12-16 · Recovery and registration, before new observations

This continues decoder-composition--regword-elim-split-literal-osf in #3482.
The published recovery pin is 2daca626b2a01f608f149b0702f7b6049d94fd76.
The earlier [measurements](../README.md) used an older tree and ×1 output.
The original library test was unfinished. Complete it and recheck the
safety and coverage of the transfer before deciding what to carry forward.
Preserve those measurements and their original scopes.

Use the actual 0.5.31 source at 36f630fede3cc69cb7c5995becd1f69a59a372b8
for all new VM comparisons. This is a research overlay only. The ideal-parts
model is stale. No workstation spending or production change here.

### Why another representation?

The existing census supplies a specific ceiling. Across 233 large blocks it
counts 21,672,913 literal commands out of 26,567,581 steps, in 2,475,557
runs. If each command is already one byte of output or the address of one
substitution, those 21.67M literal lookups could become about 2.48M copies
before cuts. Long words can still dominate bytes. #3200's OT_P12 cut tape
by a quarter but decoded 12-bit IDs back into *all* the original lookups
and lost 6% CPU. #3204 and PackedQuantumV4 copy literal runs, but construct
a mask and compact exceptions into a second variable-length sequence.
This new arm removes that compaction, variable framing, mask storage and
the dense ID decode together. The target includes acquiring the commands,
their evacuation and their final consumption. The existing stage assays
place traversal plus spelling around 28% of the worker clock. This is room
for an experiment, not a prediction from the old machine.

For every 16 codes below 4096, store the sixteen low bytes intact and
concatenate the high nibbles into one 64-bit integer in increasing order.
The low plane is output interrupted by substitutions. Each nonzero nibble
both **locates** and **addresses** a substitution. If h is nonzero, let
i = floor(ctz(h)/4). All positions before i, after the preceding
substitution, are complete literal bytes. At i the dictionary index is
256 times nibble i plus low byte i. Clear just nibble i, repeat, then
copy the literal suffix. Every cell consumes 24 bytes independently of
its contents. A last partial cell must clear all padded controls. The
same cells survive evacuation unchanged. Do not create extra live
per-block storage beyond stock plus bounded local scratch.

### Frozen gates and bounds

* First check an executable oracle over the exact shipped tours of the
  first two pinned Wikidata windows. Reconstruct every code and every
  byte of every admitted tour from the planes, charge physical page
  rounding and count the copies after 16-position cuts. Require coverage
  of at least 90% of Open steps, zero discrepancies, at least 20% fewer
  tape bytes and at most 45% as many logical copy commands as stock
  steps. A miss stops this encoding. Passing funds an actual constructor.
* Compare shipped OSF, #3482 PackedQuantumV4 and the new safe-Rust path
  with the same production planner. Include #3567's B3 spelling where
  compatible. The original PackedQuantum controls are research-only
  and subject to audit. If unsafe or unavailable, substitute a safe
  executable control and disclose the boundary. Check actual direct
  placement by count, tour admissions and fallbacks separately. Run the
  ordinary unforced API as well as matching the direct-placement branch
  by replacing only its hardware admission on this VM. No fake i9 claim.
  The primary forced execution asks for ten threads, as in #3528.
* Require byte identity against libbzip2 on valid inputs and exact
  result/error agreement with stock on truncation, bit and CRC damage,
  short cycles, empty and mixed streams, RLE1, dense and arbitrary data.
  Stop and repair any correctness failure before timing. No new unsafe.
  Keep phase-one refusal restartable and all post-evacuation results
  clamped and repeated like stock. Test boundaries and the library.
* Development on the first two windows only, resident compressed
  input, 1 worker direct kernel diagnosis plus full output, up to
  10 balanced rounds per variant. Up to two further *different*
  mechanisms for an observed acquisition or consumption bottleneck.
  Do not tune against the final corpus. Examine stage times separately
  from untimed route witnesses and uninstrumented elapsed comparisons.
  Rank viable candidates by combined paid traversal and spelling cost.
* Freeze final arms before one complete held-out screen, including the
  full canonical Wikidata ×4 API cell (partly overlapping development,
  838,800,784 output bytes) and the disjoint remaining windows. Each
  process starts fresh. Charge acquisition, allocation, fallback, CRC,
  ordering, all bytes and assembly to API return. Report the distinct
  consumed wall, CPU, faults, output capacity and peak RSS costs.
  Separate full optimization builds on 1.99.1, paired randomized or
  reversed rounds, at least eight and at most twelve per scored cell.
  Use paired geometric mean ratios with two-sided descriptive 95%
  Student intervals on log differences. No trimming. Keep failed rows.
  Treat VM results as exploratory only. A qualification candidate needs
  correct output, at least 5% lower primary API time versus stock with
  upper endpoint below parity, point improvement versus the strongest
  comparator, no more than 3% peak RSS increase and no detected material
  guard loss. An unresolved result can justify a distinct follow-up
  only with clear physical evidence. Retain results either way.
* Finite cap from recovery, through 15:44 UTC including validation, up
  to 900 child decode invocations and 1,200 timed child CPU seconds.
  Reserve departure before the lease and earlier than the finite
  15:55:41 custody deadline. No queue action. Keep the original frozen
  results unchanged. Tool, build and untimed check failures are recorded
  separately. If a binding gate remains, preserve the exact continuation.

## First execution

The independent [oracle](oracle.rs) replayed the 37 real tours in
[data/oracle.tsv](data/oracle.tsv), 4,318,947 steps. Every code and every
byte agreed. All 18,715 pages cost 7,186,560 bytes instead of 9,582,080
with the new fixed size. Counting runs after cell cuts, the 784,120
substitutions and 595,878 nonempty literal runs total 1,379,998 logical
copies (31.95%). These counts are the representation test, **not** a
physical store count. The actual writer may issue empty-run speculative
stores and replay part of one page.

[stage.py](stage.py) now inserts [the paid implementation](nibbles.rs)
into the pinned safe traversal. The phase-one anchor replacement and
restoration, total coverage, single root cycle and follower validation
are stock. Admission additionally bounds all codes to 12 bits and all
whole pages to the dead link storage. In the shipped compact dictionary,
entries 0 through 255 are literal singletons. No spill is eligible.
A partial quantum has zero-filled controls. The two 16-byte projections
are read only from the initialized 48-byte quantum, including at most
16 speculative bytes past each projection. Each page is read through
a slice disjoint from the output prefix. On a failed checked transfer
the cursor returns to the start of the same page. The current page,
remaining segment pages and later segments evacuate as 96 little-endian
u32s per page at their original page IDs. A second pass can then use
the full n+16 bytes. Every fixed write begins below n, a LONG uses the
remaining bound, and a short cycle repeats. No refusal can use overwritten
links. The final pass has one 384-byte stack page.

On the generated [edge cases](edges.rs) the address plane produced 176
exact tours and 528 link-preserving refusals across reused arenas. The
26 decoder cases in the guard tables agree on length, full bytes on
success, and exact error including context on failure. This includes
the AVX2 control, B3 and the new implementation.

The initial eight balanced direct single-worker pairs on the first two
windows have substantial cgroup contention. Relative API time for
nib/stock is 1.0080 [0.6303, 1.6122], CPU 1.0067 [0.6582, 1.5399].
This cannot determine direction. The object contains two vector packs
for the low projection and a longer deinterleave, shift and repack
sequence for the nibble plane. The sparse loop feeds each trailing-zero
scan through the previous variable shift, tag extraction and shift back.
Identify the stage before spending the two distinct rescue opportunities.

### First distinct rescue, before observation

One transformation of the serial tag path is warranted by the compiled
code. In the ELF at 1795292e… the nonfinal loop at 0x6fffd uses a
trailing-zero scan, variable right shift, mask and variable left shift
before it can clear a digit and find the next address. This repeats
784,120 times. A *pair of position planes* can remove that dependence
and also cut the number of cell boundaries in half. Put the high
nibbles of the even positions in one u64 and the odd ones in another.
In a nibble x, the high bit of x OR ((x AND 7) + 7) marks x nonzero
without carry into the next nibble. Shift even markers down two and OR
with odd markers. Now every event i occupies bit 2i+1 of a single 64-bit
word. Extract one set bit, clear with m AND (m-1), and issue subsequent
addresses independently. The literal projection is now 32 bytes with
one suffix. Charge the changed acquisition and the longer runs.

The initial VM batch was too noisy to identify the expensive stage.
For the stage assay use eight fresh one-worker development calls,
shadowing the same live pre-walk links inside a real decoder. Measure
the complete constructor and writer by Linux thread CPU time through
rustix's safe clock interface. Alternate the arm order in reversed
pairs. Require full matching bytes for every shadow. All timings start
after a matched private copy of live links, and use the real dictionary
and newly allocated page metadata. Include tape, evacuation and repeat.
These are diagnostics. Only separate uninstrumented decode_parallel
executables count in a whole-output comparison. Rank by the geometric
mean combined-stage ratio for all eight, no trimming. Also retain
independent route-only checks. If the position planes lose to the
original, keep the original in the final screen.

### Final screen plan, before any held-out call

* Primary, eight pairs of fresh direct ten-thread x4 calls. Every round
  includes stock, B3, PackedQuantumV4 and exactly one of nib and pairs,
  determined by the stage ranking above. The strongest comparator is the
  faster of B3 and PackedQuantumV4 by paired geometric mean API ratio to
  stock in this cell. The 3% peak RSS guard uses the ratio of geometric
  means of per-process peaks.
* Two guards with eight pairs each. Compare stock and the candidate on
  the untouched ten windows at the same direct ten-thread setting, and
  on x4 through the untouched public admission check at ten threads.
  Record a material API loss when the guard ratio exceeds 1.03 and its
  lower endpoint exceeds 1. Show uncertainty and all point estimates
  even where this cannot detect a loss.
* Before each cell verify every full result against the reference file,
  including each of four copies. Distinct diagnostic route builds may
  print placement, budget, epochs, fallback and movement counts. Their
  intervals, RSS and debug checks do not score. The API benchmark uses
  the original uninstrumented release build method. Seeds 7482, 7483
  and 7484 respectively determine independent shuffled and reversed
  pairs, with each pair optionally protected by the shared advisory lock.
  Timing order is primary, held out, ordinary admission. An incomplete
  cell is inconclusive. The finite cap in the first registration applies
  across the entire investigation.

### Final arms locked at the stage ranking, before full inputs

All 1,184 clocked block replays were byte-identical to their production
counterparts and all eight full development results matched libbzip2.
The shadow binary SHA-256 was
`8c69f2d61a1204683cc0faab4fd80a65a89e790b84ba361df5efef4ffaeb0319`.
The stage assay used the per-thread CPU clock under shared VM load.
After waiting behind two other batches, the optional advisory lock was
withdrawn before any child ran. The eight calls took 36.924 s elapsed
and 7.096 CPU s including the diagnostic wrapper.

| arm vs stock | page bytes | constructor | spelling | combined CPU | combined 95% interval | wins |
|---|---:|---:|---:|---:|---:|---:|
| nib | 0.7500 | 0.6671 | 0.9420 | 0.8243 | 0.6900 – 0.9846 | 7/8 |
| pairs | 0.7500 | 0.8199 | 1.0363 | 0.9456 | 0.7766 – 1.1515 | 6/8 |
| pq | 0.9038 | 0.9581 | 0.8609 | 0.9262 | 0.7014 – 1.2230 | 6/8 |

On this sample the unexpectedly stronger change was in acquisition,
despite the extra packing operations. The arithmetic rescue exchanged
one dependency for interleaving cost, event construction, parity
selection and second fixed transfers on runs over 16. Select **nib**
by the [registered rule](#first-distinct-rescue-before-observation).
Use input order stock, nib, pq, b3 for the primary, stock and nib for
the two guards. No further variants. Preserve [raw stage observations](data/shadow.tsv).
The stage ratio is diagnostic. The paired API score remains decisive.

## Whole-output result on the shared Xeon VM

**No timing pass.** The [four fresh-process exact checks](data/exact-x4-10-direct.tsv)
each returned 838,800,784 bytes identical to four copies of the libbzip2
reference. The subsequent [32 uninstrumented calls](data/x4-10-direct.tsv)
had matching full folds and output sizes. All eight measured rounds are
included. A single advisory lock covered the four-arm batch. Independent
builds still shared the four-CPU cgroup.

| direct 10-thread x4 arm / stock | API ratio [95%] | CPU ratio [95%] | API wins |
|---|---:|---:|---:|
| nib | 1.19892 [0.94198, 1.52595] | 1.15365 [0.96415, 1.38039] | 2/8 |
| B3 | 1.01040 [0.73527, 1.38849] | 1.05056 [0.85779, 1.28665] | 5/8 |
| PackedQuantumV4 | 1.18536 [0.96363, 1.45811] | 1.06050 [0.86824, 1.29535] | 2/8 |

Against B3, the faster nonstock comparator here, nib/B3 API was 1.18658
[0.81118, 1.73570]. The page mechanism missed the 0.95 point threshold
by about 0.249 ratio units, missed the confidence condition and did not
beat the strongest comparator. The stock API median was 6,396 ms and
nib 7,174 ms. These medians differ from the paired estimand. Absolute
times in this shared VM are unsuitable as hardware projections.

The nib/stock consumed-time ratio was 1.32364 [0.93253, 1.87877],
child-process wall 1.31509 [0.92958, 1.86047], and peak RSS 1.00048
[0.99957, 1.00140], with median peaks 932,074 and 932,102 KiB. Minor
fault ratio was 1.00044 [0.99951, 1.00136]. Both returned exact-sized
vectors. Both user and system CPU point ratios were adverse (1.11336
and 1.26447). The user/system split is descriptive. The public API
result gives no basis to claim that the saved stage CPU transferred, nor
to assign the entire loss to contention. No i9 queue or adoption request.

### The two guard comparisons with stock

The [ten disjoint windows](data/hold-10-direct.tsv) returned 176,400,166
bytes each. The [ordinary admission comparison](data/x4-10-api.tsv)
returned the same 838,800,784 bytes as the primary. Both sets of
[holdout](data/exact-hold-10-direct.tsv) and [ordinary](data/exact-x4-10-api.tsv)
exact checks agreed with libbzip2. All 16 additional pairs scored.
The ratios are nib / stock, with the same paired log method.

| measure | disjoint, direct 10T | x4, normal admission 10T |
|---|---:|---:|
| API | 0.82237 [0.56845, 1.18971] | 1.18244 [0.91776, 1.52346] |
| API wins | 7/8 | 2/8 |
| consumed | 0.78510 [0.61557, 1.00132] | 1.31282 [0.82460, 2.09010] |
| child wall | 0.77133 [0.63616, 0.93523] | 1.26856 [0.84175, 1.91178] |
| CPU | 0.84240 [0.65069, 1.09058] | 1.11052 [0.92377, 1.33502] |
| peak RSS | 1.00321 [0.99730, 1.00916] | 0.99720 [0.99325, 1.00116] |
| minor faults | 1.00268 [0.99650, 1.00889] | 0.99650 [0.99262, 1.00040] |

The disjoint cell's child wall time favors nib. That clock includes
loading compressed bytes and consuming the output. The corresponding
API interval includes parity. A material guard loss was undetected by
the registered test, despite the unfavorable ordinary API point ratio.
This does not establish equivalence. Both x4 API comparisons point
toward a slowdown. Each has a wide interval. The clocks outside the
API can move independently on this host. For example, in the first
ordinary nib row, folding the already returned bytes consumed another
40.38 seconds of elapsed time. It remains in [all scores](data/scores.tsv).
The three conditions missed in the primary are decisive for this screen.

### What the implementation actually removed

All four [separately metered builds](data/routes-direct.tsv) took the
direct path with ten workers. Each accepted 932 tours with 106,270,324
steps and zero tour fallback. B3 was active on all 932. Stock and B3
recorded 236,302,336 bytes of page-rounded tape, PackedQuantumV4
214,863,872 and nib 177,226,752. The metered durations sum overlapping
worker spans. They are unsuitable as API timings.

The [direct movement witnesses](data/movement.tsv) count successful
Rust transfers, including speculative stores and replay. Their
[byte accounting](data/requested.tsv) uses 16 bytes for each fixed
copy and actual requested lengths for LONGs. Both builds again used
ten workers and exactly the same steps. The direct reserve request
was 962,315,200 bytes in both cases. The [normal API witnesses](data/routes-api.tsv)
used stream assembly, each making four epoch reservations, peaking
at 1,517,431,424 bytes of vector capacity before returning a vector
of capacity 838,800,784. They traversed the same tours. The nib
movement counts agreed across both paths.

| x4 count or sum | stock | nib |
|---|---:|---:|
| literal transfers | 86,691,652 | 25,058,148 |
| nonliteral short transfers | 12,746,140 | 12,757,016 |
| LONG transfers | 6,832,532 | 6,840,300 |
| all spelling transfers | 106,270,324 | 44,655,464 |
| LONG bytes | 681,844,192 | 682,774,776 |
| requested spelling bytes | 2,272,848,864 | 1,287,817,400 |
| bytes copied into dead links | 130,296,720 | 40,344,576 |
| bytes reopened from dead links | 130,296,720 | 40,344,576 |

The ten-thread constructor saved 25% of the tape with the same 461,528
pages. Its representation let it evacuate 105,064 smaller pages where
stock expanded 32,574,180 unread codes to u32. The total bytes copied
into dead links fell 69.04%. For nib the final pass also reconstructs
a local 384-byte array per reopened page. Stock reads the u32s directly.
These are sums over blocks. The memory backing each worker is reused.

Compared with the ideal copy count, the [training witness](data/train-nib-moves.tsv)
issued 1,792,275 transfers including unnecessary writes for empty runs
and page replay, versus the oracle's 1,379,998. On x4, nib issued
57.98% fewer spelling transfers than stock even after the 18,644
extra substitutions from page replay. The requested spelling lengths
fell 43.34%, or 985,031,464 bytes. Consecutive stock literal transfers
overlap by 15 bytes. Adjacent stores can touch the same cache line
many times. Neither this sum nor the page total measures memory-bus
traffic, executed machine instructions or the critical path.

The structural premise survived a charged implementation. Its economic
premise remains unresolved. Under a simple serial-share model, a
0.8243 stage ratio would need a 28.45% initial share of critical-path
time to save 5% overall, even with no other costs. The older stage share
is a different machine and a different clock. This run cannot supply
that missing premise. Bounds, digit dependencies, overdraw, replay and
the surviving 683 MB of LONG copies all remain in the implementation.
The opposed holdout and x4 estimates cannot identify a single cause.

The separate [disjoint route check](data/routes-hold.tsv) accepted all
196 tours at ten workers on both arms, 22,248,634 steps. Requested
spelling lengths fell 43.20% there and evacuation bytes fell 69.03%.
The relative movement change is very similar on these different inputs.
Every x4 nib transfer count, including LONG bytes and page replay,
equals four times the sum of the two disjoint measurements. This
reconciles the counters with the inputs independently of timing.
All scored final batches used the advisory lock. The unscored holdout
route witness ran after a lock timeout with no earlier child started.

### Validation and decision

[Nine staged binaries](evidence.py) were exercised in the
correctness checks. Five had the hardware admission removed and four
used the ordinary API. Every [normal API guard](data/guards-api.tsv)
and [additional control check](data/guards-ordinary-controls.tsv)
matched the earlier direct results on all 26 valid and damaged inputs.
The [compiled driver table](data/compiled.tsv) covers the four ordinary
arms only. Each one's decoder rlib linked into the original `ab` example
and accepted the `mibz2-whole` parallel protocol. The check drivers use
unoptimized glue and contribute no timings. For each arm the source
trees for direct and ordinary builds differ only by the single
hardware admission call.

The [archival check](evidence.py) reconciles 118 screen children,
234 guard calls, eight development shadow calls and the oracle.
The 361 child invocations stayed inside the 900-call budget. The
recorded screen CPU plus the complete shadow harness totaled 523.116
seconds against the 1,200-second timing budget. This excludes fixture
generation, builds and untimed tests. Every measured cell completed.
The direct screen and both guards used the full registered order.

For setup, `lbzip2` was unavailable. Reference checks used libbzip2.
The first attempt to build the separate check driver omitted Cargo's
manifest directory for an example macro. A later hash read raced a
still-linking control. Both were addressed before the complete
compiled validation. Neither attempt involved a scored run.

Retain these executable constructions and the [review package](TRANSFER.md).
There is no default-path change, adoption, ready signal or workstation
request. A materially different design would have to demonstrate paid
survival of the movement reduction on the public clock.

The [0.5.31 library ledger](data/library.tsv) covers all 288 tests of the
ordinary nib API build. Across serial batches of the same optimized
test binary, 282 passed and six were ignored by the source. There were
no failures. I ended the original serial command after the long
permutation case completed, when its entire remaining tail was
already covered by the other batches. Cargo reported SIGTERM on that overlap.
The ledger records the union of completed individual tests.
