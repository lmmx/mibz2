# When a ready block must vacate its worker

decoder-composition--validated-prefix-slack. Freeze before new trace reductions.
Retrospective, prior aggregate outcomes and trace schema seen. One archive,
no new machine time, two hours local budget. This addresses the
[private prefix](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1414-independent-exposure.md)
and [direction](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1411-inverse-placements.md)
responses. Earlier pool work counted bytes waiting and simultaneous
workers. Ask instead when *the very same finished block* can be early for
the reader yet late for the next job. Independent of the pending
[tour interaction](https://github.com/lmmx/mibz2/pull/3078).

## Evidence and comparison

Use all 12 traced PCa0nLt production-window **anchor** observations in
bench-pool-delivery-delay, 3daa2cdaf5fca64a12abf8e06b532e2770366407,
Wikidata ×4 with supplied construction, nine workers and 36 slots.
Neither a paid reader nor the tour. Verify evidence and rerun original
score. Preserve UNTESTED for delay attribution. No inference on the
delayed arms. Refuse incomplete jobs, inconsistent order, missing
workers, incorrect byte totals or any failure to reproduce all original
wait, admission, ready and take times at zero perturbation.

Compare two explicit event models. In A shift each Ready independently,
propagating through the caller chain only. In B a worker's next slot
request follows its prior Ready by the recorded gap. Its SlotGot follows
the later of this request and the reader opening its window, with the
recorded nonnegative residual. Candidate i ≥ 36 becomes admissible at
base i−35, observed at that ReadWait under the same lock. Earlier jobs
are initially eligible. Carry original SlotGot to Ready elapsed spans
except for the intervention. Both models keep subsequent reader request
gaps from the last take and the take residual over max(request, ready).
Time to last Taken, with constant final tail. Fixed worker assignment
and residuals. No rescheduling, changed memory service, buffer reuse,
atomic assignment order or lock competition model. Timing thought
experiments only, neither bounds nor forecasts for a real implementation.

Shorten each post-Huffman DecodeStart to DecodeEnd span by floor(1/8)
as a common unit, leaving validation necessary. Report total removed
worker span, direct clipping at the block's own original request,
end advances in A and B, and B's gain over A. Negative control, a
private prefix that moves neither validation nor worker reuse, gives
zero. If median B−A exceeds 2 ms with positive third order statistic,
prioritise the timing of worker reuse over optimising earlier private
prefixes alone. Otherwise this experiment supplies no such priority.

Reverse question. For each block independently, find latest Ready
compatible with unchanged final take in B, by backward max-plus slack.
Test whether at least half the jobs with ≥50 µs local headroom
(ReadWait−Ready) would consume their global slack with a 50 µs
extension in ≥9 rounds. If yes, reject that local headroom rule as a
standalone guide to where extra construction can be hidden. Otherwise
report the fraction without declaring safety. Distinguish individual
from simultaneous tolerances. Report medians and sorted 3rd and 10th
values, all rounds, no arm substitution.
