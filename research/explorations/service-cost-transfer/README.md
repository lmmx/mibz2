# Does processor time measured on some files give other files'?

The critical-path model ([README](../critical-path-model/README.md)) scored PARTIAL. What it has left to explain is mostly the
time the work takes, not when the work is scheduled. So this asks the earlier question directly, and changes no scheduling rule.

**Status:** designed, and rehearsed twice end to end on a VM whose times decide nothing. Nothing here has been timed on the i9.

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
