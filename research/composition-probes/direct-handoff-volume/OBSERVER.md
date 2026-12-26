# What the counters themselves could cost

[Rule](OBSERVER-RULE.md) at `5f40acbce` · [All calls](observer.txt) ·
[Reader](observer.py). Reproduce from the repository root with

    python3 -B "$P/observer.py" | diff -u "$P/observer.txt" -

**About 0.45 ms per place** of the 12.35 ms first-call gap in the
old default i9 instrument is consistent with reading its counters.
That price includes initial calibration. It leaves the 0.5.38
[release bounds](EXIT.md) unchanged.

## Count the reads inside the right bracket

On 0.5.33 a new guard reads its per-thread counter group once, then
64 more times. The measured group deltas span 64 differences while
the surrounding wall clock covers 65 reads. Use enabled task time
per **difference** on that pass, role, layout and repetition.
The stage stack then takes a snapshot on every transition and once
at the end. For each stage multiply its charged windows by the
role's mean empty difference. There are 73,263 such windows in
a first direct call. Calibration ends at the first counter snapshot
of that partition, so add it separately once.

| Layout mean of three first calls, worker-ms | Enabled default | Price | Enabled JCC32 | Price |
|---|---:|---:|---:|---:|
| Block stages, 63,672 windows | 1,442.618 | 26.556 | 1,440.109 | 26.926 |
| Discovery, 10 windows | 27.688 | .004 | 28.314 | .004 |
| Other, 9,581 windows | 25.436 | 4.003 | 25.707 | 4.066 |
| ↳ caller in other | 7.472 | .251 | 7.963 | .239 |
| ↳ helpers in other | 17.964 | 3.752 | 17.744 | 3.827 |
| Calibration outside the partitions | .511 | .511 | .518 | .518 |

Only discovery, other and calibration are in the gap. Read prices
cover 15.74% and 15.82% of enabled other time, rising to 20.88%
and 21.57% for helpers. Even doubling the read price leaves 17.43
and 17.58 active worker-ms in other, including 6.97 and 7.49 on
the caller. All first-call forecasts held. Empty reads omit stack
and accounting work and cannot reproduce the cache state between
jobs. Carry this as a sensitivity case. There is no measured
counter-free value for these individual brackets.

## Can the read price predict an outside counter?

Compare the six later guarded sums in the core pass with seven
fresh, unmodified processes less seven separate file-read controls.
All three drivers match the output lifetime in this comparison.
On direct and serial calls that means **disposal inside the timer**.
The streaming drivers do not collect the output. There is no
pairing by row number. The guard sums exclude calibration. All
four events in each control report the same run time and 100.00%
running. `en` in the control columns uses that run time at displayed
precision. The counter scope includes launch and cleanup. The
measured controls check lengths, with no output hash.

Signed difference from the external mean, divided by that mean.
“Once” subtracts a single empty-read price for each window.
“Closer” counts smaller absolute errors in the 6 × 7 × 7 individual
comparisons, which share observations.

| Direct | Metric | Raw | Once | Closer / 294 |
|---|---|---:|---:|---:|
| default | Instructions | +1.964% | +0.096% | 294 |
| JCC32 | Instructions | +1.831% | −0.004% | 294 |
| default | Cycles | +2.985% | +0.935% | 287 |
| JCC32 | Cycles | −0.941% | −2.919% | 188 |
| default | Task duration | +2.897% | +0.836% | 287 |
| JCC32 | Task duration | −0.866% | −2.840% | 189 |

**The default cycle prediction missed.** The correction helped
more than 75% of the cases there. The aligned result went the
other way on the means, even though a majority of individual
contrasts improved. A multiplier that forces exact agreement on
instructions would be 1.051 and 0.998. For cycles it would be
1.456 and −0.476. Serial instruction discrepancies also fell,
to +0.071% and −0.115%. The streaming instruction discrepancies
grew in absolute size, to −0.368% and −0.323%. The read price
has better support for the direct instruction totals than for
an adjustment to time.

On the direct core pass, enabled other time rose by 40.88 and
36.45 worker-ms from first to later calls. The caller added 42.10
and 37.17 while helpers used 1.23 and .72 less. The caller share
also exceeded 100% of the increase in instructions on both layouts.
This localizes the extra activity to the one role responsible
for releasing the output. It cannot assign the entire change to
disposal or to a specific call site. Keep the [cost map's boundary
allowance](../../cost-map/results/release-prices.json) separate.
