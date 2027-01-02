# Does processor time measured on some files give other files'?

The critical-path model ([README](../critical-path-model/README.md)) scored PARTIAL. What it has left to explain is mostly the
time the work takes, not when the work is scheduled. So this asks the earlier question directly, and changes no scheduling rule.

**Status:** ran once on the i9 on 1 January 2027, 0.5.42 at 382b6d85. Verdict: **DOES NOT TRANSFER**, in four of 13 judged cells. What follows the result is the plan as it was reviewed.

## Result

[report](results/report.txt), [score](results/score.json), [predictions](results/predictions.json), from `service-cost/run-20270101T183609Z.tar.gz` on `evidence` (sha256 278d4843…). Scored again from the raw rows: the same.

**Within one dump it carries over. Between corpora it does not always.** The three held-out December files miss by 0.3% to 1.6% on average in 11 of the 13 cells. In the other two, `decode_parallel` at 2 and 4 threads,
they miss by 2.5% and 3.3%. All four failures have x4, the only file from another corpus, as their worst: predicted 9% too dear in memory at 10 and 20 threads, and 7% to 9% too cheap in `decode_parallel` at 2 and 4.

| | left out, mean / worst | held out, mean / worst | same speed for every file, held-out mean |
|---|---:|---:|---:|
| `decode`, 1 thread | 0.9% / 1.5% | 0.4% / 0.6% | 1.9% |
| streaming, 10 threads | 1.1% / 2.2% | 0.7% / 1.0% | 6.9% |
| in memory, 10 threads | **3.3% / 8.8%** | 1.5% / 2.4% | 10.8% |
| whole output, 10 threads | 1.3% / 3.2% | 0.9% / 1.4% | 13.4% |
| whole output, 4 threads | **3.5% / 8.6%** | **3.3%** / 4.0% | 5.3% |

**A refused block gets dearer with company.** Its extra processor time (`b`) is 0.8 ms in one-thread `decode`. At ten threads it is 3.8 ms in streaming and 9.7 to 9.8 ms in the other two. That is two files' evidence, c00's 19 such blocks and
c02's 11, and it is a fitted number. Why is not shown. c02's own fallback stage is only part of it: between two threads and ten in memory it grows by 22 ms, and wiring, spelling, the driver and the walk by 28 to 47 ms each. But c05, which has no refused block,
has most of that growth too. Such blocks are rare: [288 windows across a whole dump](../../composition-probes/difficult-block-fallback/README.md) held none in 9,849 full blocks (at most 0.03%), and these cluster at the
start of the dump, where c00 to c03 come from. This matters for predicting those files, and not for the decoder's speed.

**c02's missing 15.6 ms is mostly work.** At ten threads in `decode_parallel` it takes 26% longer than the published rule says: 20.9% more processor time, and 4.3% from fewer processors busy. Streaming on files with no refused block is the other way about: 9% to 10% longer, nearly all of it
from fewer processors busy.

**One thread in the three contracts is another kernel**, as expected, and the form misses it by 5% to 8%. In memory there x4 also drifted by 6.1% during the run.

**The price audit's rule** ([RULE.md](../../cost-map/demand/RULE.md)) gives its own answer on c01 and c06: the transfer account missed by 5.4% on average and the plain one by 4.6%, so the transfer account earns no follow-up.

**What follows.** Processor time on December Wikidata at ten threads can be priced from other files of the dump, to about 2%. It is not a price for other corpora, and text8 misses by up to 79%. As registered, the next price has to be per path or
per block, and no scheduling rule is changed to hide this. The refused blocks are not worth a mechanism.

**Noticed afterwards: the in-memory pool's work gets dearer with more threads.** It was not in the plan, and is not judged:

| processor time, ms (processors busy) | decoder | x4 | c04 |
|---|---|---:|---:|
| in memory, 2 threads | pool, 2 workers and the caller | 819 (3.0) | 521 (3.0) |
| in memory, 10 threads | pool, 9 workers and the caller | 980 (9.5) | 664 (9.5) |
| streaming, 4 threads | streaming decoder | 838 (4.8) | 545 (4.8) |
| streaming, 10 threads | streaming decoder | 853 (6.2) | 548 (5.8) |

That is 20% on x4 and 27% on c04. The number of busy processors and the size of the pool change together, so the cause is not shown. Finished output waiting in the shared cache was one guess. The [wait-reasons](../wait-reasons/README.md) run bounds it:
with hashing many finished blocks wait and without it almost none do, and 0.5.42's decoding of x4 costs 0.8% [-0.3, 1.9] more. Clock speed, memory bandwidth and the shared cache are not told apart here. The [next run](../busy-neighbours/README.md) held the decoder still and changed the number of busy
processors on purpose: about 85% of the rise above five cores comes with other cores decoding, and none with cores that only spin.

**Corrected 1 January 2027.** This section first said that streaming and the in-memory reader take the same processor time with the same number of processors busy, from their cells at 4 threads. 0.5.42 gives the in-memory reader the streaming decoder there, so those cells are one decoder timed twice and show nothing
about the two. `decode_parallel` at 4 threads, and at 2, is that decoder too, with a copy into its output added, which a price fitted to open-kernel stages has no term for. The verdict and every number above this section are unchanged.

## The successor, as registered

- **Prior evidence.** On one thread, prices from x1 predict c02 and c05 within 1.6% in both 0.5.41 and 0.5.42
  ([0.5.41](../../cost-map/calibrations/v0.5.41/validation.json), [0.5.42](../../cost-map/calibrations/v0.5.42/validation.json)). At ten threads the same method is
  2% to 21% too fast. With each role's own processor time in the replay, x4's walls come within 3.1% in all twelve cells
  ([diagnostics](../critical-path-model/results/diagnostics.json)).
- **Defect.** No file but x4 has had its processor time recorded above one thread. A wall that misses therefore cannot be given to dearer work or to waiting.
  c02 takes 15.6 ms of 75.6 more than the published rule says.
- **Mechanism, which can be false.** A stage's processor time depends on the contract, the number of threads and the path a block takes, and not otherwise on the file.
- **Exposed gain if it holds.** No decoder speed by itself. A proposed reduction's effect on a file's *processor time* can be priced before it is timed there. Its effect on the wall cannot:
  that needs the critical path, and a price for work that overlaps other work says nothing about it.
- **Reassessment.** Work began 1 January 2027, 13:20 UTC: at 60 minutes, is the run rehearsed and the scorer able to fail; at 90, is it frozen and in review. If not, it is cut to the ten-thread cells.
  **At 60 minutes:** rehearsed end to end on a VM, and the tests hold cases where the verdict must not be TRANSFERS. It continues whole.
  **At 90 minutes:** frozen and reviewed once, as not fit to queue: the held-out files could not test `b`, drift could hide a failure, and "waiting" claimed more than was measured. Those are corrected here, and one-thread
  cells of the three contracts are added. It is in re-review.

## What is predicted

A cell is a contract at a thread count: one-thread `decode`, and streaming, in-memory and whole-output asked for 1, 2, 4, 10 and 20 threads. In each,

    processor time of a file = a x (its counts at the published 0.5.42 stage prices) + b x (its refused blocks)

`a` is what the work costs at that thread count over its calibrated price. `b` is the extra of a block that the open kernel turns away for having too many
distinct rows (`is_refused` in the model). Both are fitted to the six known files, by relative error. Nothing else is free, and no term is added after the run.
Two rivals are reported beside it: the same without `b` (`plain`), and the other December files' average, which reads no counts at all (`flat`). Only c00 (19), c02 (11) and c03 (2) of the known files have refused blocks, so `b` rests on two files.

**What the held-out files cannot test.** c01, c06 and c07 have no refused blocks, so their predictions never use `b`. The December files' priced times are also within about 4% of each other,
so a flat guess may pass the held-out half, and `flat` shows by how much the prediction beats it. The half that can really fail is leave-one-out: x4 tests `a` on another corpus, and c00 tests `b`, mostly from c02.

| files | use |
|---|---|
| x4, c00, c02, c03, c04, c05 | known: the fit, and each predicted from the other five |
| c01, c06, c07 | held out: predicted and written to `predictions.json` before they are timed |
| text8 | eight copies of the benchmark's text, not Wikidata: predicted and shown, never in the verdict |

Earlier experiments have decoded c01, c06 and c07 with other builds, so they are not new to the project. They are new to this model: no time of theirs was used for its prices, its form or its
limits, and the fit never reads one (`score.predictions` refuses). Their counts are known, because the predictions need them.

## What the run decides

Written before any timing of this run ([plan.json](plan.json), [score.py](score.py)).

**TRANSFERS** if, in every one of 13 cells (`decode` on one thread, and the three contracts at 2, 4, 10 and 20), the mean absolute processor-time error is at most 3% and the worst at most 6%, both for the known files left out one at a
time and for the held-out files. Otherwise **DOES NOT TRANSFER**, naming the cells. Then the price has to be per path or per block, and no scheduling rule is changed to hide it.

TRANSFERS would mean that `a` carries over to unseen December Wikidata, and that `b` is supported by the known files alone. It would say nothing of other data.

**Three cells are timed and reported but never judged:** streaming, in-memory and whole-output asked for one thread. One worker there runs another kernel (`bwt::Cells`), and the published prices are the open kernel's, so the
form is known to be wrong before the run. The critical-path run's walls say so: put through this leave-one-out they miss x4 by 9.7% to 13.7%, where two threads miss it by 2.3% to 3.2% (found in review).
Those contracts need one-worker prices of their own, and these times are what would be needed to make them.

**Processor time, and processors kept busy.** At ten threads each file's wall over the published rule's is the product of two measured factors: its processor time over the rule's, and the
processors the rule says are kept busy over those that were. The first one's share is taken in logarithms, with a 95% interval from resampled rounds: above half is *more* (or *less*) *processor time*, below half
*fewer* (or *more*) *processors busy*, across half *undecided*. Where the two pull apart by more than 3% each, it is *opposed* and has no share. Within 3% of the rule's wall it is not divided.

Neither factor is a cause. Processor time includes stalls on memory shared with other cores, page faults and changes of clock. Fewer processors busy includes serial work, the start and end of a call, and dear work that
fell on the thread everyone waits for, as well as waiting for runnable work. This run does not separate on-core stalls from waiting; the sampled cycles an instruction only hint at the first.
An account of where the time was is not what removing it would gain.

**Drift.** x4 is timed again among the held-out files, because those are timed after the known ones. Where its processor time has moved by more than 2%, a cell whose held-out error is over the limits by no more than that
movement, or under them, is **UNDECIDED**. A larger error still fails, and so do the known files. An undecided cell keeps the run from TRANSFERS. UNDECIDED is a final outcome of the one attempt, and is not run again.
Drift corrects no number. In the rehearsal on a shared VM x4 moved by up to 35%.

**Stages.** Three rounds of sampled stages on x4, c02 and c05 at ten threads, and at two for the in-memory reader, show which stage is dearer where a file misses, with
its cycles an instruction. They are described, not judged.

## It replaces the price audit's run

This registration replaces `bench-planner-demand-i9` (766c34591b), which was never queued. Its c02 and c05 stage passes are made here. Its c01 and c06 stay held out, and their walls,
frozen in [`demand/frozen.json`](../../cost-map/demand/frozen.json) before any timing, are scored here by [its rule](../../cost-map/demand/RULE.md): the transfer account earns a follow-up
only if its mean, worst and bias are all smaller than the plain account's over the eight cells. That does not enter the verdict above. Its cache-pressure counters are not run.

## Running it

`just bench-service-cost-i9`: one attempt, 0.5.42 unmodified with a driver added to its examples ([driver.rs](driver.rs)), which reads the process's processor time at the same two
points as the wall. A changed file, missing counters, predictions that the known files do not give,
or predictions written at any other time than between the two halves make it VOID. So does a wrong output: every `decode` and `decode_parallel` result is hashed; a reader is hashed once in each process before
its timed calls, which check the length. Files with no pinned hash are held to the first output seen, and every block's own checksum is checked by the decoder. A VOID, a failure or an undecided run is kept and not retried to change a verdict.
`validate.py` is its dry run, and `test_transfer.py` holds cases where the verdict has to fail.
