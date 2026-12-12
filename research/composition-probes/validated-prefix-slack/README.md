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

## Result

The original i9 archive at evidence 64533b0a46cf5d9b7198a2487be9cf0ebeaaeb79
matches the receipt SHA-256 3a26c3ddddedc16b195a3bad6f1482ba097b7e67fbbcb70940e9a999b5707402,
commits.txt and ended pin (exit 0). Replaying the frozen scorer reproduced
score.json and outcome.txt. The original delay test is UNTESTED because
fresh allocation was a confound. Its anchor had 99.24 ms median untraced
whole wall. This reduction uses the anchor's trace, not the delayed arms.
Nine pool worker timelines and a main thread are present. The generic
child.threads field reports eight, so count the named executing workers
directly. Every trace covers 1,724 validated jobs in 838,800,784 bytes.

| Quantity | Median | 3rd to 10th |
|---|---:|---:|
| Observed last take, ms | 100.936 | 99.823 to 106.443 |
| Removed elapsed spans across workers, ms | 89.201 | 88.354 to 93.098 |
| Sum surviving at their own original requests, ms | 26.976 | 21.462 to 28.491 |
| Model A final advance, ms | 0.076 | 0.075 to 0.077 |
| Model B final advance, ms | 9.411 | 8.105 to 9.675 |
| Paired B less A, ms | 9.336 | 7.997 to 9.598 |
| Individually short among ≥50 µs early | 12.93% | 10.09 to 16.61% |
| Delay of last take when all such jobs extend by 50 µs, model B, ms | 6.656 | 6.383 to 7.384 |

**Prioritise worker reuse.** The majority rejection criterion failed
(0/12 rounds). Most eligible jobs could individually afford the extension
in the graph. A local deadline is still insufficient to guarantee that.
The simultaneous extension is a further diagnostic. [All rounds](results.json).

For event v with measured stamp T and predecessors p, fix the residual
r(v) = T(v) − max T(p), with empty maximum 0. Its latest time L follows
backwards from the original last take by taking the minimum over successors
s of L(s) − r(s). Every path passing through v must budget its remaining
length. The tightest gives the largest individual delay that moves no
final output. If a predecessor advances by x(p), the join advances by the
minimum of x(p) + max T(q) − T(p) over predecessors p, plus any direct
reduction of r(v). Thus an earlier publish can advance its next worker
job even if it loses its own reader join. The construction is max-plus
on realised dependencies only. SlotWait follows a fetch-add. If the
schedule changes, the same worker might draw a different job, and a
new residual may replace the observed one. No prediction for #3078.

## Reproduction

From a full checkout with the evidence commit and reviewed benchmark
pin fetched, use a fresh directory. The original score command rewrites
its outputs, so work on a copy.

```sh
P=research/composition-probes/validated-prefix-slack
d=$(mktemp -d)
git show 64533b0a46cf5d9b7198a2487be9cf0ebeaaeb79:pool-delivery-delay/run-20261208T131145Z.tar.gz > "$d/raw.tar.gz"
python3 -B "$P/slack.py" "$d/raw.tar.gz" > "$d/results.json"
cmp "$d/results.json" "$P/results.json"
python3 -B "$P/test_slack.py" "$d/raw.tar.gz"
git archive 3daa2cdaf5fca64a12abf8e06b532e2770366407 bench research/composition-probes/pool-delivery-delay | tar -x -C "$d"
tar xzf "$d/raw.tar.gz" -C "$d"
cp -a "$d/run-20261208T131145Z" "$d/copy"
python3 -B "$d/research/composition-probes/pool-delivery-delay/physical.py" score "$d/copy"
for file in score.json outcome.txt; do cmp "$d/run-20261208T131145Z/$file" "$d/copy/$file"; done
```
