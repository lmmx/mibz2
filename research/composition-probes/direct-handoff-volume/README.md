# What can be removed between blocks?

**[Handoff, 26 December](HANDOFF.md)** has the exact S pin, rebuild
commands, review status, unfinished checks and raw evidence. The
[individual counts](INDIVIDUAL.md) and [queue sensitivity](PACKING.md)
complete the single-worker readback. No workstation timing for S.

[Scope and chronology](PROTOCOL.md) · [Original i9 evidence](LEDGER.md) ·
[28 prices](PRICES.md) · [First experiment](S-COUNTS.md) ·
[Workstation comparison](i9/README.md)

**The target needs 41.89 ms.** On the archived 0.5.38 ×4 runs, paying
all the CPU charged to decoding inside a perfectly packed call leaves
at most **6.72 ms** of median improvement under the stated clock
allowances. Some worker cleanup may run after return. This limits
what we can say about idle capacity inside the API. The first test
removes work at a handoff inside the decoder.

* [The caller's ticks](CALLER.md) bound the hole from below. The
  [worker exit correction](EXIT.md) separates CPU charged to
  decoding from CPU physically inside the API.
* [Replaying the queue](DISPATCH.md) at historical block prices
  separates the ordered prefix, last plans and draining writes.
  One long interruption can cost more than the ordinary tail.
  In the [recorded orders](GATE.md) workers could run out of
  eligible jobs before the last plan even started. At request ten
  this occurred at 12–25 of 1,724 fronts per ×4 order. The
  [blocking plans](POSITION.md) span 125 of 233 Program positions
  in one copy. On the long distinct prefix large runs held the
  front in 38 of 41 cases. Time lost on the workstation is unknown.
* [Eight versus ten direct workers](WIDTH.md) in an older build
  cost 10.6–12.1 ms over ideal scaling. The shell and child clocks
  disagree on what to charge to the CPU proxy. The split is unknown.
  [An older pool returning separate blocks](POOL.md) loses
  4.32–5.66 ms on the same width step. This time the CPU clocks
  are too coarse to decide the share due to extra work. The
  [user-mode increase](TICKS.md) alone survives a 22 worker-ms
  error allowance on the full means.
* [The 0.5.35 memory-controller samples](DRAM.md) require 41.21 GB/s
  at the target if traffic stays fixed. At the best measured control
  rate the shortfall is 621 MB per call. Current traffic is unknown.
  In the [paced memory control](PACED.md) the average writer needed
  13.00 ms more on fresh pages, with 0.41 ms less time lost to the
  last finish and joins. The timing split belongs to that control.
* [How the 6.72 ms limit follows from the clocks](OCCUPANCY.md).
  Misses, fault handling and bookkeeping can all consume CPU. None of
  this calculation identifies CPU time with useful decoding.
* [The stage ledger](LEDGER.md#which-work-is-inside-the-stage-totals)
  and [two tighter partitions](BARRIER.md) use older, instrumented
  0.5.33 first calls. Of 156.87 ms, 144.52 ms per place are in block
  stages, 2.77 ms in discovery and 9.58 ms elsewhere, default layout.
  A matched current stage sum is missing. Each figure has its own
  denominator and version.
* [The enabled clock](CONTEXT.md) gives a [lower bound on activity](COVER.md)
  independent of per-stage offsets. At least 5.10 of the 12.35 ms
  gap in the old default build had active task contexts. This can
  include measurement overhead, stalls and kernel work. At the
  [empty-read price](OBSERVER.md), 0.45 ms per place in this gap
  would pay for calibration and counter reads. That price explains
  the extra direct instructions better than the extra cycles.
  The [disposal allowance](CONTROL.md) for historical median calls
  would overdraw three of seven fresh uninstrumented controls.
* [The handoff audit](LEDGER.md#ownership-and-repeated-work-on-the-current-source)
  follows the information from discovery through publication and return.
  [The price list](prices.txt) gives a ceiling, charges and a net prior
  for each idea. Overlapping rows cannot be added.

## First comparison, S

For one byte value, the ranks that successive bands will receive are
already in ascending order. Their destinations need not be. The
downstream length editor uses only the bands whose **endpoint interval**
overlaps that byte's range. With the existing vector writer, recover those
bands from the completed links using a search per byte. Keep the same
record even when the interval overlaps but no individual target lies in
the overlap. See [the change](s.patch), [the search](sparse.rs) and
[the old-writer oracle](links_audit.rs).

The new path covers 928 of the 932 full ×4 blocks. In a single-worker
instrument, the whole wiring bracket executes 28–32% fewer guest
instructions across two inputs and two layouts, including recovery.
[Checks and prices](S-COUNTS.md) give a reason to test the wall forecast
of **124.66 ms**. There is no measured speedup for this change yet.

The [cache diagnostic](CACHE.md) failed its original reconciliation.
An independent count of enabled stores explains the discrepancy down
to the last lane on a held-out file. On a separate reading of the
global counters, S trades 36% fewer loads for 2.8% more lower-cache
data misses in a 256 KiB Wikidata model. The [next consumer](CONSUMER.md)
offsets 29–33% of the extra events on two inputs. Whole-call
instruction counts fall 1.18–1.33% in those simulations.

## Evidence and review

* [Local decision](S-RULE.md), [reproduction](S-HARNESS.md) and
  [data manifest](results-S/manifest.txt). Use the repository compiler
  with the locked dependencies. The overlays apply to temporary trees.
* [Physical decision](i9/RULE.md) and [pre-submission correction](i9/BATCHES.md).
  One attempt, four batches of three measured rounds. Only uninstrumented
  public calls decide. Metered controls account for elapsed worker time,
  with a separate direct comparison at one and eight requested threads.
* [Validation procedure](i9/README.md). No production decoder or API
  change. The review branch isolates S on the original source. The
  ongoing [investigation branch](https://github.com/lmmx/mibz2/tree/research/direct-handoff-volume/research/composition-probes/direct-handoff-volume)
  also tracks launch and admission work. Keep the three interventions
  separate until their effects are known.

**Local decision.** The [public and library checks](S-CHECKS.md)
passed the local rule. [Additional shape checks](CLOCK-GRID.md)
exercise the accounting code beyond the initial ×1 and 256-block
ordered-event checks. [Retrying the same scratch](RETRY.md) covered
17,124 deliberate refusals and a separate stream with 94 natural
page shortages. The [moving results](https://github.com/lmmx/mibz2/tree/research/direct-handoff-volume/research/composition-probes/direct-handoff-volume/results-S)
retain the follow-up records.

[The later published reader](TRANSFER.md) also passed the S
comparison with no patch changes. Both entry and retry kept the
metadata collector off. The compiler moved the plan into a
separate function on that parent. No timing claim transfers.

The [240 additional input shapes](DENSITY.md) reach recovery on
100 blocks where the six standard controls never did. When recovery
reads over half the old endpoint count, it uses 79–81% of the
gross saving under the branch penalty model. All 960 additional
error reports matched.

To review this registration, check the search against `src/open.rs`
at `935239c7f9ea`, then run `just validate-bench-direct-handoff-volume-i9`
on the review branch. The opt-in in `bench/coop_measure.py` preserves
the diagnostic records that would otherwise be lost during normalization.
Only the validation branch includes the registration and its live row.
The review branch is for an exact-head verdict and validation. Keep
it out of master. A separate authorized row would name the final
head, PR and independent review.

## Further accounting

In [the three earlier drivers](ROLES.md), the streaming reader
spent 299 ms assembling and receiving blocks when it kept the
output, just 2.4 ms when it returned blocks without assembly.
Which driver was faster depended on whether the output was kept.

The [earlier handoff](BOUNDARY.md) saved 7.47% of default ×4 API
time on the older i9 pair, 3.92% on whole-process wall. The effect
grew with the number of blocks. The [historical spread](RESOLUTION.md)
shows why much smaller changes can be hard to distinguish in twelve
pairs. [The signed clock analysis](EXIT.md) gives 3.93–6.69 ms per
place after counting CPU charged to the release call. An unknown share
of worker cleanup could finish after return.

The [older reuse comparisons](LIFETIME.md) separate a roughly 2 ms
change in uncovered time on the first ×4 call from costs of faulting
and disposing of output on later calls. [Matching the controls](COLD.md)
accounts for 3.21 of 5.03 ms in the older public call. The same
switches added 2.91 ms of CPU per place. The [worker reuse trial](T-CHECKS.md)
passed its local screen in both layouts. Older i9 data shows how extra
CPU could consume its benefit. At the paced control price,
[80–97% of the extra system time](RESIDUAL.md) on repeated ×4
calls tracked the destination. User CPU offset much of that
change. Charging it again as a separate saving double counts.

[Public system calls](RETIRE.md) explain why requests of eight and ten
can each start 18 threads over the call in the original on this fixture.
Only the latter uses the two direct waves. T saves nine starts but the
caller still releases 53–57 address ranges after shrinking the result.
The [handoff protocol](SCANNER.md) preserves the initial scan
barrier and needs no second barrier to acknowledge the assignments.
In [the thread traces](PARK.md), 53 of 54 assignments to retained
scanners involved a successful wake from the caller. The measured
order says nothing about their time cost on the i9.
On the older i9 [first discovery pass](STRIPE.md), the caller used
55–57% more cycles per instruction than its helpers with about 1%
fewer instructions. The excess disappeared in all twelve later core
passes. Both old and new filters give it fewer checks than average.
The [resident-page check](RESIDENT.md) finds at least 18 MB
disappearing in the state drop and another 31 MB on the final
return through scratch destructors. [The speculative tail](PRESENCE.md)
accounts for 30,155 absent pages at shrink, no backed pages.
[A narrower admission check](D-CHECKS.md)
saves 124 file reads on a fresh ten-core fixture and 41 on a hit.
[The order of admission calls](D-ORDER.md) shows when 83 can come back.

The direct epoch also takes [6,906 mutex entries](WAKE.md) before
waits and reacquisition. [The front predicate](FRONT-PROOF.md)
explains why 1,724 finish broadcasts cannot be the first wake
a waiter needs. The paper price is small. There is no fourth build.

[The data behind a finish](VOLUME.md) amount to 274.36 MB on ×4.
Job count alone can miss the fraction assigned to another thread by
45.93 percentage points. Output length reduces this to 8.24 points.
At least half the output changing hands would imply at least 116.30 MB
of the logical data, with no direct inference about cache transfers.
Holding plan assignments and order fixed, the [best choice of
finisher](LOCALITY.md) can keep just 7.90–16.98 MB more on the same
worker on the four ×4 orders at ten. The gain is smaller than the
original U charge even at full transfer exposure.
When both roles may change, [worker paths](PATH.md) show that
61.7–81.9% of transferred bytes must still change workers at that
order. Most of the rest would need a worker who did another job
between publication and finish.
The [best joint assignment](JOINT.md) keeps 19.81–43.76 MB more
local on the four ×4 orders at ten. If there can be no intervening
job on that worker, this falls to 6.37–13.82 MB. All 104 maxima
have integer certificates. The forecast underestimated the
opportunity on the four long orders.
[Counting other jobs' writes](DISTANCE.md) leaves room for
8.74–17.03 MB of originally switched data at pickup, even granting
each job its own best path in a 256 KiB private LRU model. On
the long prefix only 2.10–4.19 MB passes that test.

[Initializing tape storage](REGROW.md) is another large write in
planning. A single carrier alternating short jobs and long tapes
would be refilled with 203.40 MB of zeros on ×4. In the
[concurrent traces](RECYCLE.md), 142–152 MB were initialized on
the four calls requesting ten. Most already fit existing storage.
At least 78.6% of these bytes receive tape data in the same job.
[Keeping short results apart](TAPE-PRICE.md) could remove most of
the fills in those orders. At an older per-byte price, with half the
cost displaced to the next writer, this is 0.22–0.24 ms on paper.

## State at 11:43 UTC, 26 December

[Review-only PR #4100](https://github.com/lmmx/mibz2/pull/4100)
is pinned to `df265e0787fd0e9f445748cb6e45ea6f175d5079`.
The repository's exact-head checks validated 24 applicable jobs
and omitted eight by path at policy `a60552acc7de`. The registered
recipe passed [validation](https://github.com/lmmx/mibz2/actions/runs/51904095480).
An offline rehearsal at the same head built all six children,
validated the diagnostic reader and reported no uncovered commands
(recipe key `b91fa55b859865ca46741e2ef625d34dcf1911238d304b5e98fc9c289ae26547`).
An independent verdict is still required before a workstation request.
No timing attempt so far. The [worker reuse comparison](T-CHECKS.md)
and [admission comparison](D-CHECKS.md) passed local checks and
remain separate.
