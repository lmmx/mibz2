# How much does the block order itself leave idle?

**0.768 ms per place** on ×4 in the reference replay. None occurs
while there are still plans to issue. The 40-plan window reaches 31,
including 22 awaiting finish at their own peak. These maxima need not
coincide. A delay on one worker can change this answer by several ms.

This is a counterfactual calculation under the [rule](QUEUE-RULE.md)
frozen at `51174cca0`. It uses the one-epoch dispatch order at
`935239c7` and historical 0.5.35 prices. The [release lower bound](CALLER.md)
is 3.926 ms at ten under its clock assumptions. Normal job granularity
looks small on that scale. **Do not subtract the two.** This replay has
simultaneous arrivals and free synchronization. Its input service
demands alone sum to 1,359.625 worker-ms. That already exceeds ten
times the observed 0.5.38 median wall of 125.768 ms. It cannot predict
an absolute release time or tell whether workers were preempted.

## By phase

All values are lost capacity divided by actual places in ms. The first
phase ends when the last plan is issued, the second when all planning is
complete. A finish advances the output prefix as soon as it starts.

| Ordered work | Places | Early | Late plans | Draining writes | Total | Limit on last two |
|---|---:|---:|---:|---:|---:|---:|
| ×1 | 10 | 0 | 0.570 | 0.427 | 0.996 | 2.365 |
| ×4 | 1 | 0 | 0 | 0 | 0 | 0 |
| ×4 | 8 | 0 | 0.502 | 0.404 | 0.906 | 2.299 |
| ×4 | 10 or 20 requested | 0 | 0.423 | 0.345 | 0.768 | 2.365 |

The last line has ten places either way. One and eight here are forced
direct schedules. Held prices remove contention differences by design.
The largest plan and finish are 1.601 and 1.026 ms. Even if all other
places sat idle throughout both maxima, it would cost at most
9/10 × (1.601 + 1.026) ms after the last plan assignment. Before that
point the loss has no such bound from the last two jobs.

The ×4 tests hit the forecasts. Early loss <0.2, terminal 0.2–1.4,
total <1.5, peak ≥15. Spelling reweighted by long spells and moving
run planning to finish gives 0.572. Adding 2 µs to each job gives 0.780.
Making plans 20% shorter or longer gives 0.381 or 1.070. All five shapes
were below 2 ms, with no loss at one place. Independently jittering
service by up to 30% gives 0.653 median, 1.091 at the 95th percentile
and 1.175 maximum of 64. All 64 stayed clear of the window limit.

## One long residence

Add a delay to just one of the 932 Open plans, covering every such
position separately. Keep the place occupied throughout. Each run
satisfies Δwall = delay / 10 + Δidle per place. This charges the
added worker residence once. A real involuntary wait could count as
unoccupied CPU time within that residence.

| Added (ms) | Median Δwall | Median Δidle | Worst Δwall | Early >2 ms | Terminal >2 ms |
|---:|---:|---:|---:|---:|---:|
| 2 | +0.327 | +0.127 | +2.000 | 0 | 5 |
| 5 | +3.190 | +2.690 | +5.000 | 880 | 20 |

For the 2 ms pulse even a **negative** change occurred (−0.199 ms).
An altered order of issue can pack the final jobs better. For both
pulses, zero-based plan 1,682 gave the worst early loss and plan
1,722, the last Open, gave the worst terminal loss. Its 2.568 and
5.268 ms terminal losses exceed the corresponding 0.754 and 0.748
medians, as predicted. These counts are exposures to constructed
events. They are not estimates of how often an event happens.

The rule deprioritizes fine scheduling of ordinary jobs alone. It keeps
**delayed planners** on the list. Look for large condition waits
and exit skew in the real diagnostic, and for evidence of off-CPU
delay inside job brackets. Neither an aggregate wait nor a large
last-block cost identifies the stall by itself. No change to the
queue, admission window, first-touch strategy or physical decision.

## Verification

[Output](dispatch.txt) · [Source](dispatch.py). Use the [input setup](S-HARNESS.md)
including `corpora` and `$S/out/blocks-default` at the two certified
hashes. The original block facts are checked against the cost-map table,
including the tiny blocks. Sum the capacity from the span and level rules.
The two initial estimates 240,578,728 and 962,315,200 bytes cover both
payloads. The [thread records](results-T/default.txt) confirm one epoch
at ×1 ten and all four ×4 widths. No reservation failure is modeled.

    python3 -B "$P/dispatch.py" "$S" | diff -u "$P/dispatch.txt" -

A completion heap and an independent earliest-start recurrence agree
on every assignment. Clipping issued intervals gives the same empty
capacity as accumulating vacant places on events. Both check the final
extent, termination and dependencies. Tests also include ties, a
constructed full window, concurrent final writes, and 500 seeded short
cases. The independent estimate and width checks were expanded after
the first replay. No price, job, scheduling rule or verdict changed.
