# A cold scratch effect and a different price for warm pages

In the archived 0.5.35 experiment, **keeping the scratch after the
first call reduced uncovered time by about 2 ms per place on ×4**.
There was no warm scratch to reuse yet. By contrast, once a destination
was warm, almost all the gain went through scheduled CPU work.
Keeping threads made the first call more occupied but no faster on
the point estimates. The three costs should stay separate.

[Forecast and contrasts](LIFETIME-RULE.md) at `18ff8ba3a` ·
[Full paired results](lifetime.txt) · [Code](lifetime.py) ·
[Independent inputs](lifetime-inputs.txt). This is a secondary analysis
of [the older i9 study](../../whole-output-provisioning/r3/README.md).
S below always means its retained scratch, W retained workers and B
retained destination. None is a new decoder arm. File D here means the
1,200-block distinct prefix. The new tests use all 3,532 distinct blocks.

## What the first call gives up

These are mean *reductions*, in ms. T is wall time. C is the surrounding
user plus system CPU interval divided by ten. H is T − C. Use paired
round differences, 12 default and 8 aligned. Brackets are descriptive
95% t intervals. The CPU reads straddle the API marks, and some
[worker cleanup](EXIT.md) may escape the latter. H includes idle
capacity, serial work's other nine places, preemption and clock edges.
No additive fault or cache penalty on top.

| Input and build | 0 − S wall [interval] | C | H [interval] | W − SW, H | Fewer faults, 0 − S | Extra final free in S (ms) |
|---|---:|---:|---:|---:|---:|---:|
| ×4 default | 2.52 [0.21, 4.84] | 0.48 | 2.04 [1.74, 2.34] | 1.91 | 108 | 2.93 |
| ×4 JCC32 | 1.58 [−3.19, 6.34] | −0.27 | 1.85 [1.58, 2.11] | 1.78 | −87 | 3.04 |
| D default | 6.44 [4.84, 8.05] | 2.33 | 4.11 [3.62, 4.61] | 3.59 | 860 | 6.40 |
| D JCC32 | 4.49 [1.67, 7.32] | 0.10 | 4.39 [3.68, 5.10] | 4.26 | 1,371 | 6.61 |

In `attempt_room` the caller drops fresh scratch after the epoch,
or leaves the same classes of object in an outer structure. The
destination and shrink are still fresh. The H difference survives
both layouts and both controls. Its sign, the small fault change and
the extra final release support a **deferred teardown** explanation.
The late free follows six calls and includes a status read. No direct
drop timer or proof of exact attribution. In particular the aligned
first-wall interval crosses zero on ×4. Earlier worker-owned drops
[stopped](../../../frontier/dead-ends.tsv) after moving cost into the
epoch or increasing CPU. Do not bank the 2 ms or reopen them here.

When comparing public less staged directly on cold ×4, H increases by
0.758 [0.407, 1.109] or 0.898 [0.591, 1.206] ms, default or aligned.
This also mixes route checks, setup and teardown. It gives a scale
for the admission question, without timing discovery by itself.

## Starting fewer workers

On cold ×4 the historical W arm starts nine workers in the timer and
uses them for discovery and the epoch. It retains them beyond return.
With the same scratch policy, positive entries would mean less time
in W.

| 0 − W | T [interval] | C | H |
|---|---:|---:|---:|
| First default | −1.67 [−4.17, 0.84] | −2.21 | 0.54 |
| First JCC32 | −2.13 [−7.38, 3.12] | −2.75 | 0.62 |
| Repeat default | 0.48 [−0.39, 1.35] | −0.37 | 0.85 |
| Repeat JCC32 | 0.59 [−0.89, 2.06] | −0.30 | 0.89 |

With scratch already retained, the incremental repeat benefit at ×4
falls by 0.70 and 0.43 ms. Both interaction intervals include zero.
At D it falls by 2.68 [1.35, 4.02] and 2.14 [0.13, 4.15] ms. There
is little basis to add separate scratch and thread savings. Even
on the first call, keeping the workers changed more than the launch
count. This wrapper has its own channels, per-decoder locks and
worker state at exit. Both ×4 cold upper endpoints exceed 0.30 ms,
so the frozen downgrade condition did not fire. The [one-call T](T-CHECKS.md)
price is still a hypothesis. These clocks give no positive first-call
wall evidence for it.

## Why a page is worth less than its system time

Repeats are averages of calls 2–6 within each round. Positive means
saved by keeping the named object. F is the change in minor faults.
U and K are user and system CPU per place. T = U + K + H before
rounding.

| Input and layout | Difference | T | U | K | H | F |
|---|---|---:|---:|---:|---:|---:|
| ×4 default | 0 − S | 6.25 | 1.34 | 2.26 | 2.64 | 14,651 |
| ×4 JCC32 | 0 − S | 6.45 | 1.74 | 1.89 | 2.83 | 14,957 |
| ×4 default | 0 − B | 14.22 | −8.97 | 23.11 | 0.07 | 204,210 |
| ×4 JCC32 | 0 − B | 14.63 | −8.06 | 22.96 | −0.27 | 204,846 |
| ×4 default | SW − BSW | 15.63 | −7.56 | 23.12 | 0.07 | 204,786 |
| ×4 JCC32 | SW − BSW | 15.66 | −7.78 | 23.36 | 0.08 | 204,809 |
| D default | 0 − B | 17.35 | −7.11 | 24.21 | 0.25 | 207,282 |
| D JCC32 | 0 − B | 15.66 | −8.03 | 24.07 | −0.37 | 206,754 |

Warming the destination saves roughly one fault per 4 KiB but adds
7–9 ms of user CPU per place. These observations do not say how much
came from cache misses, overlap with zeroing or different scheduling.
In default ×4, keeping B saves another 44.95 ms of immediate free
per call, and pays 43.82 ms extra once at the end. Averaging all six
calls, 11.87 + 44.95 − 43.82/6 = 49.52 ms saved including frees.
That value is outside the target's definition. The unchanged public
contract returns the vector to its owner. No credit for a destination
kept across calls.

## Audit

All 616 archived process records reproduced the original verdict byte
for byte. The 280 processes in these contrasts contribute all 1,680
calls. Inputs, hashes, roles, order, workers and every archived lap
checked. The first validation draft incorrectly required strictly positive
system CPU. Twelve BSW repeat calls recorded 0.0 at 0.1 ms resolution.
They are legal recorded values and all were retained. No data was
regenerated. All 52 directional and threshold checks held. Weak or
adverse wall intervals above are part of the result.

Use the [scratch setup](S-HARNESS.md) with the original raw truth,
block certificates and compiled `examples/cut`. The first command
independently checks the 1,200-block file digest and both libbz2
outputs with the exact safe digest function from the original probe.
The second command only reads the archives and checks the manifests.

    python3 -B "$P/lifetime.py" --references "$S" | diff -u "$P/lifetime-inputs.txt" -
    python3 -B "$P/lifetime.py" | diff -u "$P/lifetime.txt" -
