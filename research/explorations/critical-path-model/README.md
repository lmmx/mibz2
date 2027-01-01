# Predicting walls from the critical path

All eight of 0.5.42's held-out predictions were too fast: 9.0% on average, 20.6% at worst
([calibration](../../cost-map/calibrations/v0.5.42/validation.json)). The published rule adds up processor
time and divides by the parallelism of the calibration run. This replaces the division with a replay of each
route's own scheduling. The i9 run scored it **PARTIAL** on 1 January 2027: far closer than the division at ten threads, outside its own
limit on the worst cell, and wrong about one of the slowed roles. The published calibration is not changed.

## Result

One attempt of `bench-critical-path-i9` at 5b03ed96, 0.5.42, scored by the rule [written before it](#what-the-run-decides)
([report](results/report.txt); bundle `critical-path/run-20270101T130416Z.tar.gz` at evidence 8890e941). Errors are predicted over measured.

| held-out files c00, c03, c04 | cells | bias | mean absolute | worst |
|---|---:|---:|---:|---:|
| replay, 2 to 20 workers | 36 | +0.3% | 4.2% | **27.4%** (limit 12%) |
| the same, each layout once | 21 | +1.4% | 4.7% | 27.4% |
| replay, ten workers | 9 | -1.6% | 2.2% | 5.7% |
| the published division, ten workers | 9 | -13.0% | 13.0% | 27.8% |
| replay, one worker (a borrowed price) | 9 | +30.8% | 30.8% | 36.0% |

The bias near zero hides two errors of opposite sign. The in-memory reader at two workers is predicted 9 to 27% too slow; without those three
cells the replay is 1.2% too fast and its worst is 6.9%. The predicted 90% intervals held 31 of the 36.

**Interventions.** 16 of 17 agree. Four of those could hardly have failed (`refuse-29` on c04, and on c00 when streaming), so 12 of 13 that
test a cause do. 100 us more a block in the scanner costs ten-worker streaming 37.0 ms of the 37.4 added; 200 us more in its workers costs 0.5 ms of
74.8. **The one that fails:** 100 us more a block in the caller of the in-memory reader costs 11.5 ms [10.3, 11.9], predicted 4.6.
Lifting the row limit on c00 gains 16.2 ms in memory and 13.9 on the whole-output route, where 9.9 and 9.7 were predicted.

**Service, not scheduling, is what is left** ([diagnostics](results/diagnostics.json), `diagnose.py`; outside the rule, and on x4, which is development data). With each
role's own measured processor time put into the replay, x4's wall is within 3.1% in all twelve cells, and the 12.4% miss at two in-memory workers becomes 1.4%.
The slowest station alone, from the same prices, is worse than the replay at ten workers (6.1% against 2.2% mean).

**Contention is not a straight line.** Two copies of one-thread `decode` cost what one does, four cost 1.06 times and ten 1.59 times, where the
straight line said 1.02, 1.07 and 1.22. At equal instructions the cycles rise 1.46 times, so most of it is stalls on the core and the rest the clock. This is why two
in-memory workers came out too slow, and it may be why refused blocks gain more than predicted.

**Next:** measure how processor time a stage carries over between files and worker counts (`service-cost-transfer`), before any change to the scheduling rules.

## #4233's forecast, after the event

A hindcast (`hindcast_4233.py`): the walls were known, nothing is fitted to them and no frozen prediction changes. #4233 forecast 26.5 to 29.5 ms on Wikidata
with 215 to 228 ms of processor time. It measured 33.9 and 259 ([readback](../../composition-probes/stream-critpath/readback/README.md)).

- **On that forecast's own terms, the miss is mostly work.** The wall was 21% over: 17% more processor time, and 7.65 cores busy where the forecast implied 7.91. Work is 82% of the miss.
- **The replay does not rescue it.** #4233 schedules blocks as the in-memory reader does. Given its measured processor time on x4, with its own limits, the replay says 100 ms
  where 122.7 was measured. If the caller's copying and hashing are charged to the caller alone it says 108 to 136, which looks like an explanation and is not one:
  the lent arm copies nothing, and its decoding took 108.8 ms where the replay says 93 to 95.
- **So the replay is 13% to 15% too fast for the lent arm's decoding.** Hashing every byte on the calling thread, which the model's own timed calls do not do, may be most of it:
  on 0.5.38's lent in-memory reader that costs [10 ms of 108](../../composition-probes/inmem-lifecycle-consolidation/results/gap.md). The replay should not be used to forecast a
  qualification's wall until that is measured.

**Corrected on 1 January 2027.** This section first said 22% to 25% of the lent arm's 125.0 ms was waiting or misplaced work. 16.3 ms of that wall is the benchmark reading the file on one thread before
anything is decoded, which a model of the decoder has no business predicting. #4247's merge message says 9% to 12%; that took the read from the wall and not from the processor time.

## What the bias was

Found in evidence already held, with the published stage prices and nothing refitted:

1. **About 4 ms a call that no stage pays for.** The replay ends 3.5 to 4.7 ms before the clock on x4 and c05 on
   every route, except the in-memory route on c05 (7.1). The published run's x4 is 839 MB and its division hides
   this; a file 40% of that length cannot.
2. **Refused blocks.** A full block that keeps more than 27% of its rows (`DENSE_M_RATIO`, `src/open.rs`) is turned
   away by the open kernel after its front is paid for, and takes the slower walk. The calibration's corpus has none, c05
   none, c02 eleven. No count in the ledger shows them.
3. **Waiting behind them.** A route may run four blocks a worker ahead of the one it must place next. An ordinary block
   takes about 1.6 ms, so a block of more than about 6 ms stops ten workers. That is why eleven blocks cost c02 some 13 ms.

The second was tested by changing it, on a four-processor VM (seven rounds, one output hash throughout). With the limit at 29%:

| c02, limit 29% over 27% | `decode` | whole output | in memory | streaming |
|---|---:|---:|---:|---:|
| c02, eleven refused | 0.956 | 0.932 | 0.954 | 0.945 |
| c05, none refused | 1.003 | 1.003 | 1.007 | 0.978 |

Streaming on c05 should not have moved, so 2% is this machine's noise. Keeping the word overlay on after a refusal changed
nothing (0.996 and 1.014), so that is not part of the cause. [PR 3935](https://github.com/lmmx/mibz2/pull/3935) already proposes a higher limit.

**Ruled out:** the eight-worker cap in `budget.rs` (every file here gets ten) and growth of the output (every estimate is above the output).

## The inverse-BWT STOP

[PR 4232](https://github.com/lmmx/mibz2/pull/4232) stopped because 14.42 to 17.26% less worker time would save
ordinary streaming 0.104 to 0.340 ms on x1. Dividing processor time by parallelism would have promised 4 to 5 ms. The replay,
which uses none of that study's numbers, gives 0.12 to 0.14 ms: the scanner is the critical path there, and the
workers already wait for it. The same saving is worth 13.8 to 16.9 ms of the 104 ms whole-output call on x4, if it
were to be had there. So the STOP and the bias are one fault, seen from two sides.

## The account

`replay.py` has three engines, each with the source's own rules for claiming, its window and its cap on unread output: the
stream (a scanner, workers, the caller), the whole-block pool (workers, and a caller that decodes when it has
nothing to deliver), and the direct route. Every thread's time is either work in a role or waiting for a named reason
(no block scanned, the window, unread output, the next block, no block left), and the two add to the whole.

| contract | 1 | 2 | 4 | 10 | 20 |
|---|---|---|---|---|---|
| `BzReader::parallel` | stream, 1 | stream, 2 | stream, 4 | stream, 6 | stream, 8 |
| `BzReader::parallel_in_memory` | stream, 1 | pool, 2 + caller | stream, 4 | pool, 9 + caller | pool, 9 + caller |
| `decode_parallel` | stream, 1 | stream, 2 | stream, 4 | direct, 10 | direct, 10 |

(`topology/main.rs` asks the release, given ten cores of two threads. Unpinned.) At one worker the reader runs the older cell
kernel: on the i9 that took 317.7 ms on x1 where two workers, now on the open kernel, should take about 80.

**Prices.** Each block's service is its counts times the published 0.5.42 stage prices. What is added:

| term | value | from | standing |
|---|---|---|---|
| `edge` | 3.8, 5.8, 4.1 ms a call (stream, pool, direct) | x4 and c05 | fitted; what it is made of is unknown |
| `refused` | 3.4, 5.45, 4.25 ms a block | c02's eleven | fitted to one wall a route |
| contention below the calibration's thread count | straight down to the one-thread price | two published points | an assumption |
| the cell kernel, one worker | 317.7 ms on x1, by symbols | par-fused-lowt-i9 at 06f2cce2, evidence 5e3238ba | borrowed from an older release; `src/cells.rs` is the same |
| copying and fresh pages in `decode_parallel` below ten workers | nothing | | **uncovered** |
| memory bandwidth shared between a slow block and its neighbours | nothing | | **uncovered** |

The 17 registered prices are not used. They are being audited under `planner-0542-calibration`; this takes that audit as it comes.

A processor counter says where a core's slots went, not what the call would gain without the stall, so no slot percentage is used. Stalls
are separated from waiting by running copies of one-thread `decode` on cores of their own: they share memory and no
schedule, so what they slow down by is contention, and cycles at equal instructions split that from the clock.

## The run

`just bench-critical-path-i9`, one attempt, about 15 minutes of the i9. It was reviewed before it was queued
([6583219339](https://github.com/lmmx/mibz2/pull/4237#pullrequestreview-6583219339)) and has been run.

- **Walls** of the unmodified release: c00, c03 and c04 (19, 2 and 0 refused blocks), three contracts, 1, 2, 4, 10 and 20 workers,
  six rounds. They are whole blocks of three pieces of the December dump, and no term here was fitted to any of them. **They were not all unknown.**
  c00 was timed whole at one and four workers on a VM, with its 19 refused blocks and their cost published
  ([unit-price-drift](../../composition-probes/unit-price-drift/README.md)), and its spelling on the i9
  ([long-visit-residual](../long-visit-residual/pmu-i9/README.md)), before the `refused` term was chosen. Parts of c03 and c04 were timed in
  [chunk-congruent-placement](../../composition-probes/chunk-congruent-placement/README.md) and
  [calling-thread-scratch-zeroing](../../composition-probes/calling-thread-scratch-zeroing/README.md). So c03 and c04 are also scored apart from c00.
  All three come from one dump, as c02 and c05 do: the result says nothing of other kinds of data.
  x4 is timed beside them as development data. (`planner-0542-calibration` holds out c01 and c06, which are left alone here.)
- **Interventions**, in one build (`held.patch`) against itself with nothing set: the refusal limit at 29% (and still at
  most 256,000 rows, so three of c00's nineteen stay refused); 100 us more a block in the scanner; 200 us more in the workers; 100 us more in the caller. Eight paired rounds.
- **Copies**: 1, 2, 4 and 10 processes of `decode`.
- **Time on and off a processor** for every thread, from the scheduler's own record, against the replay's account. It also times what comes before the
  first worker and after the last, which is where `edge` should be.

### What the run decides

Written before it. Errors are predicted over measured walls; an error below zero is a prediction that was too fast.

- **PASS**: over the 36 held-out cells at two or more workers, bias within 3%, mean absolute error within 5% and worst within 12%; at ten
  workers all three beat the published rule on the same nine cells; and every intervention agrees.
- **PARTIAL**: the three comparisons with the published rule hold and something else does not. **FAIL**: they do not all hold.
- An intervention agrees when its measured 95% interval passes every test that applies. *Near*: it meets the predicted 90%
  interval, widened by a quarter of the predicted effect, but by no less than 1 ms and no more than the larger of 1 ms and a tenth of the work added. *Seen*: if the
  whole predicted interval is beyond 1 ms, the measured one excludes zero on that side. *Not shared*: if added work is predicted to cost
  under 1 ms, it costs less than its even share among the threads, which is what dividing processor time says. So a change that
  does nothing where an effect is predicted cannot pass.
- The time account is measured on x4 alone and decides nothing. It checks how long each role works and waits; the named reasons for waiting stay predictions.
- The nine one-worker cells are reported apart and decide nothing, since their price is borrowed. Cells that share a layout are
  counted each time they are asked for; the 21 separate layouts among the 36 are reported too.
- No cell is dropped, no term is refitted on a held-out cell, and no run is repeated to change a verdict. A wrong output, a lost record or a changed
  input voids the run.

## Files

`predict.py fit | freeze | check` · `frozen.json` the predictions, with the digests of the code and receipts that gave
them · `counts/` the per-block counts (`../../cost-map/recalibration/counts.rs`) · `held.patch` the interventions, for measurement
only · `i9/` the run, its scorer and dry run · `results/` what it measured · `diagnose.py` · `test_critical_path.py`.
