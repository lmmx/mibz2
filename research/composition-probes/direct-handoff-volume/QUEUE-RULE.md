# Does the shipped order alone force multi-millisecond gaps?

26 December 2026. A model of the existing successful one-epoch queue
at `935239c7f9ea`. Frozen before replay. No decoder variant or VM
elapsed data. Use the original [ledger](LEDGER.md), [tighter limits](CALLER.md)
and [price profile](PRICES.md). The realized plan times, release order
and faults of those release calls are unknown.

Searches through `a60552acc7de` included `prefix gap`, `finish lag`,
`direct scheduling`, `last blocks`, `queue simulation`, `critical path`,
`plan window`, `4 * workers` and `idle tail`. An older
[worker ramp and drain](../../../docs/journal/2026-11-27-explore/parallel-lifecycle-ramp-drain-teardown.md)
is about streaming. No attempt to reopen a stopped queue, window,
placement, discovery, affinity or page strategy.

## Inputs and event semantics

Replay 431 blocks once and four times in input order, including tiny
blocks. Require correspondence of output lengths, number of ordinary
and Open jobs, initial budget, workers, and the current per-block
certificates. Model eight or one as **direct** widths only, even where
the public API streams. At requests ten and twenty run the same ten
places. Simultaneous start, no launch, scan, serial setup, teardown,
lock latency, preemption or cross-worker charge. The model measures
only lack of assignable jobs in that idealized pool.

Grant a finish whenever the next plan in order is published. Advance
the output prefix on assignment. Otherwise assign the next plan up
to the fixed 4W difference between issued plans and issued finishes.
When neither applies a place has no work. Publish simultaneous
completions before another assignment. Do not delay the prefix for
a running finish. Validate every job once, precedence, sequential
assignment of both kinds, disjoint output ranges, cap, last epoch
completion, exact CPU plus uncovered capacity. Cross-check the event
loop independently. Exercise W=1, terminal finish overlap, an early
lost window and time ties on synthetic cases.

Use the repository's 0.5.35 `10t_direct` stage prices with
`block-costs.tsv`, in integer nanoseconds per block, nearest with one
ns minimum per job. Spelling and CRC go to finish. Huffman, MTF, pass
one, induction components, wiring, chase, fallback and the run plan go
to planning. No magic scan or overhead in these two jobs. This is a
shape model under historical prices. Fixed ten-place prices at all
widths deliberately turn off price changes due to contention. The sum
may differ from the actual block work at either release. No tuning to
the measured release hole.

## Report and decision

Partition lost capacity into three disjoint sums.

1. Before the last plan assignment, idle capacity can only be caused
   by the window being full at a blocked prefix.
2. From that assignment to the last plan completion, plans can still
   block finishes. Some places may be vacant.
3. After that completion, remaining finishes are independent and all
   can be assigned in order as places become available. Only the
   final running finishes can leave holes.

Let A be time of last plan assignment and R the last plan completion.
Then R−A ≤ longest plan. At least one place is busy there. After R,
work is available until every finish has been assigned. The remainder
lasts at most the longest finish. Thus the last two losses together
are bounded by (W−1) times the sum of those two maxima regardless of
which plans held the prefix. Check this on every replay. Report all
losses divided by W. Also report maximum plans issued ahead of issued
finishes and maximum complete plans awaiting assignment. This first
number includes in-flight work.

Forecast for ×4 at ten places. Under 0.20 ms of window loss, final
two losses together 0.2–1.4 ms and total under 1.5 ms. Predict at
least 15 outstanding plans at peak. Compare the idle **scale** to
the 3.9255 ms median conditional lower bound. Never call the difference
a measured residual.

* Repeat with spelling split 60% by retained rows and 40% by long
  spells at unchanged total, as in the planner. Move run planning
  to finish in that sensitivity. Also try the same base shape with
  2 µs on every plan and finish, and with plan durations 20% lower
  or higher. Keep the original scheduler. Expect under 2 ms total
  in all five deterministic cases on ×4 and no idle places at W=1.
* Stress the original ×4 service times with per-job factors drawn
  independently and uniformly in [0.7,1.3], 64 deterministic draws
  using Python `random.Random(261226)` in input plan, finish order.
  Report median, 95th nearest rank and maximum, including misses.
  Expect a 95th percentile below 2 ms total.
* To locate exposure to one long interruption, add 2 or 5 ms to the
  residence of one Open planner at a time. Use **every** such block
  of ×4. Report the extra capacity lost on the other places and the
  critical-path change, paying the delay once. Show the last copy's
  final such block separately. Predict a larger maximum tail effect
  there than the median across the full file. These are conditional
  stressors, not frequencies or claims about a real scheduler.

Only deprioritize an explanation based on ordinary job granularity
alone if all deterministic totals and the 95th jitter percentile stay
below 2 ms. Otherwise keep the model sensitive. Treat an early window
loss or a terminal effect above 2 ms in a stressed run as a reason to
look for delayed workers in the real diagnostic. No scheduling change
on simulated evidence.
