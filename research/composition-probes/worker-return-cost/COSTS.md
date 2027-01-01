# From block work to ordered delivery

Three clocks answer different questions. The i9 stock arms measure
ordinary end-to-end file Read. The i9 release calibration gives physical
service by stage on a **lent** stream in memory. Local traces put stage
and delivery events on the same timeline for ordinary Read. There are
no hardware counters for an ordinary file Read of this proposed kernel.

## Physical references

[Stock medians](data/stock.tsv) on the i9-10900K, public T10, unrestricted
CPUs 0–19. D is default and J is the JCC32 layout. The second archived
comparison provides 60 samples per cell. Drop is the median of paired
wall minus EOF, so it can differ from subtracting the displayed medians.

| Input | Wall D / J ms | EOF D / J ms | Drop D / J ms | CPU D / J ms |
|---|---:|---:|---:|---:|
| ×1 | 39.10 / 39.40 | 38.099 / 38.385 | 0.944 / 0.951 | 236.15 / 238.25 |
| ×4 | 140.00 / 140.90 | 138.865 / 139.716 | 1.155 / 1.149 | 906.75 / 914.05 |
| h06 | 39.55 / 39.80 | 38.727 / 38.925 | 0.813 / 0.916 | 218.00 / 219.60 |

The first archive gives 39.20 / 39.30 on ×1 over 128 rounds. Its stock
source preceded the version bump. It is a cross-check only. [Extraction](physical.py)
verifies the final bundles, all contained batch digests, identity,
completeness, affinity, unique rounds, termination and output hashes.

The [release driver](../../cost-map/recalibration/driver.rs) uses
`Cursor` and `fill_buf` on ×4. Divide aggregate work by four to price
one copy. Leave elapsed latency alone. [Stage samples](data/lent.json)
and [per-call clock roles](data/roles.tsv) are separate observations.
On **every** one of 36 clock calls, six threads had both rank-front and
spelling samples. A seventh previously grouped with them had only libc
or other overhead samples. This agrees with the release dispatch on the
i9 at ten requested threads, six decoders and a 24-block window.

| Stage | CPU ms/copy | M instructions/copy | IPC | Backend bound % |
|---|---:|---:|---:|---:|
| Worker rank front | 43.404 | 598.2 | 2.93 | 19.5 |
| Induction | 31.077 | 333.5 | 2.16 | 15.2 |
| Wire | 15.664 | 158.5 | 2.04 | 16.7 |
| Link chase / walk | 34.153 | 257.6 | 1.50 | 57.6 |
| Spell | 33.401 | 390.0 | 2.32 | 16.0 |
| RLE1 | 1.263 | 14.9 | 2.30 | 3.9 |
| CRC | 11.613 | 161.3 | 2.84 | 19.8 |

Mean CPU ms per copy by thread role are 176.25 workers, 33.889 scanner,
4.161 consumer and 2.203 other. Mean ×4 wall is 139.462 ms in the clock
samples. Mean scanner service is 135.556 ms. Median scanner occupancy
is 97.25% of that call's wall. This is a strong reason to check the
uncovered tail. It is a different delivery regime from ordinary Read.
The clock samples are neither per-block i9 traces nor an invariant
scanner floor under a change in shared-resource pressure.

## Ordinary Read on real blocks

[Callgrind self counts](data/counters.tsv) on the intact release,
one file read per layout and input. Units are millions. References count
data reads plus writes. Misses include reads and writes. Cache simulation
uses a 32 KiB 8-way D1 and 2 MiB 16-way last level, 64-byte lines.
Each pair is ×1 / h06. The table shows D. J and branch events are in
the ledger, with original [profiles](data/profiles/).

| Function group | Instructions | Data references | D1 misses | Last-level data misses |
|---|---:|---:|---:|---:|
| Rank front | 606.28 / 641.80 | 164.89 / 170.09 | 2.33 / 2.33 | 1.254 / 1.462 |
| Induct | 401.92 / 292.08 | 137.19 / 99.18 | 4.67 / 3.18 | 0.783 / 0.596 |
| Wire | 67.64 / 63.64 | 18.25 / 18.42 | 2.51 / 2.68 | 0.974 / 1.463 |
| Chase | 247.00 / 256.18 | 92.89 / 96.49 | 25.01 / 26.40 | 0.891 / 1.073 |
| Spell | 391.28 / 387.14 | 140.24 / 137.73 | 7.12 / 5.50 | 2.594 / 1.296 |
| RLE | 12.19 / 17.68 | 2.48 / 3.59 | 0.024 / 0.047 | 0.001 / 0.001 |
| CRC | 160.64 / 90.20 | 15.82 / 9.47 | 0.980 / 0.919 | 0.036 / 0.035 |

J chase has 250.19 / 259.44 M instructions and 25.00 / 26.42 M D1
misses. Roughly one simulated D1 miss per retained visit in both layouts,
much less last-level demand, and the physical backend stall fraction
motivate shortening the dependency chain. The smaller h06 output has
**more** retained ranks, more chase work, and much less CRC work. Scaling
all phases by output length misses this distinction. The simulated
machine serializes execution. Its function groups exclude callee work
and differ from sampled PMU attribution, especially at the wire.
These counts cannot measure physical DRAM traffic or price a miss in ns.

[Native timelines](data/native.tsv) use the same public file-backed
`ab child mibz2 10` with thread CPU and monotonic clocks. The VM sees
five CPUs, four CPUs of quota and requests ten workers. Ten interleaved
stock and traced calls per layout on each of ×1 and h06, one each on
the seven other inputs. Median **sum of thread CPU ms** per traced
call follows. Individual phase medians need not add to the median total.

| Input/layout | Rank front | Induction | Wire | Output setup | Chase | Spell + settle | Other blocks |
|---|---:|---:|---:|---:|---:|---:|---:|
| ×1 D | 156.20 | 145.13 | 31.32 | 19.71 | 82.76 | 144.62 | 7.79 |
| ×1 J | 142.89 | 131.60 | 31.89 | 17.73 | 67.44 | 144.70 | 5.98 |
| h06 D | 148.24 | 97.99 | 29.93 | 18.03 | 85.24 | 128.66 | 0.10 |
| h06 J | 150.19 | 104.80 | 30.87 | 19.09 | 88.73 | 123.18 | 0.09 |

[Insertion sites](export.py) divide worker decode at entry to queued
inversion, before wiring, just before taking output, after sizing,
after page-chase setup, and at worker decode end. Thus the first and
last bins include surrounding worker work. A block without both rank
and tour markers is charged wholly to other. The scanner interval is
issue to issue on its own thread. Caller service is take to next wait.
The VM ×1 stock wall medians were 223.8 / 208.65 ms and traced were
281.7 / 219.9. Scheduling and instrumentation matter. No ratio of
these builds is evidence for the packets. [Normalized disassembly](data/code.tsv)
matches on 11 of 13 tracked functions between stock and timeline in
each layout. The two changed functions have probes in construction
and `run_ranks`. The reader control and oracle also agree on 11,
differ in `run_ranks`, and both lack a separate page symbol.

## What is on the reader's path?

For each block intersect the interval from the ordered caller's request
to its take with issue, start, each decode phase, publication and wake.
The sum must reconstruct every call's wait. For a phase with elapsed t,
CPU c and overlap o, the CPU inside the wait lies between
`max(0,c−(t−o))` and `min(c,o)`, allowing for consecutive clock reads.
This measures overlap with the **demanded block**, not all worker activity.

| VM medians, ms | Total wait | Decode overlap, elapsed | CPU within overlap | 20% earlier by CPU | Optimistic packet advance |
|---|---:|---:|---:|---:|---:|
| ×1 D | 142.92 | 95.68 | 44.13–56.52 | 0.696 | 0.770 |
| ×1 J | 145.69 | 94.42 | 51.50–61.17 | 0.526 | 0.570 |
| h06 D | 146.45 | 87.02 | 36.93–47.42 | 0.863 | 0.956 |
| h06 J | 148.92 | 98.84 | 45.39–60.83 | 0.721 | 0.972 |

[Wait ledger](data/timeline.tsv) · [Bounds](data/overlap.tsv) ·
[Last constraints and phase effects](data/critical.tsv)

Wait saved at one block can simply reappear at the next. Let w be
request time, r ready time and c the observed wake plus delivery
residual. At fixed starts the next request obeys
`w[i+1] = max(w[i], r[i]) + c[i]`. Unroll it to the maximum of the
initial request plus all costs and each ready time plus its suffix of
costs. [Both forms](critical.py) reproduce the observed final request
and the identical 20% replay. Keep EOF and drop unchanged. Advancing r
never goes past worker start. Releasing earlier worker slots has no
feedback in this particular calculation.

All 20 terminal constraints on ×1 were rank blocks, ranging from 388
to 429. Even deleting **all** measured chase CPU alone moves the median
endpoint just 0.427 / 0.325 ms. Deleting all spell and settlement CPU
alone gives 0.615 / 0.618 ms. These changes overlap. The last column
gives each block its measured removed fraction of both phases including
LONG, RLE1 and CRC, with no construction or discount. That intentional
overcredit still leaves very little exposed elapsed time.

## Physical service scenarios

[Model](model.py) scales per-block median CPU by stage to the physical
service totals above. Charge the 5.676 ms worker residual once, shared
over output setup and other blocks. Charge 16.782 ms to the caller,
the measured consumer plus the entire difference per copy between
ordinary D ×4 CPU and lent calibration CPU. Vary it by ×0.7 and ×1.35.
Use six FIFO workers, the actual block sizes, 24 places, a 12 MiB
ready gate with an eight-place progress floor at issue and decode,
and release at take. This approximation omits preemption, wake races
and cache feedback. Only ×1 normalizes the block shapes. Hold the
difference between its modeled span and physical wall constant
(4.354 / 4.317 ms), including EOF and drop.

[Earlier LONG price](../../cost-map/results/release-prices.json) is
8.685 ns at 5.3 GHz, warm and one thread on 0.5.35. Clock-scaled to the
4.899 GHz profile it is 9.395 ns. This assumption has a separate
optimistic sensitivity. The [overlap factor](../../cost-map/plan.py)
was fitted on earlier **wall** gains. Applying it to positive composed
service before replay is a conservative modeling choice. With it, the
credit for a block is its actual join count times 25.424 core ms divided
by 15,545,671 joins, clipped to the block's service. The pressure grid
also tests the full undiscounted saving.

| Central replay, ms | Physical stock | Model stock | Free constructor | Save | Save at −20% all worker service | Save at zero worker service |
|---|---:|---:|---:|---:|---:|---:|
| ×1 D | 39.100 | 39.100 | 38.996 | 0.104 | 0.154 | 0.771 |
| ×1 J | 39.400 | 39.400 | 39.060 | 0.340 | 0.456 | 1.136 |
| ×4 D | 140.000 | 140.767 | 140.663 | 0.104 | 0.154 | 0.771 |
| ×4 J | 140.900 | 141.925 | 140.877 | 1.048 | 1.314 | 1.994 |

[All scenarios](data/exposure.tsv). Savings use model stock as the
comparator. The ×1 stock match is fitted. The ×4 check repeats the ×1
shapes four times with a single residual. In each ×1 baseline, block 429
is the last binding delivery. Its 108,582 ranks leave 45,028 packets.
Only 64 compressed bytes remain from the start of block 430 through
the trailer. Even if earlier work catches up, the final substantial
block still has to be issued, decoded, published and taken.

**How fragile is this result?** [Individual trace replay](data/stress.tsv)
preserves each whole call's variability while fixing the same physical
stage totals. Its raw ×1 spans vary from 36.59–54.71 ms D and
35.72–49.92 ms J, sometimes already over measured wall. Packet advances
are 0.46–2.99 ms D and 0.54–1.37 ms J, medians 0.89 / 0.92. These are
stress scenarios, not confidence intervals. They show why the smooth
median case cannot establish a universal limit.

The [uncalibrated transfer](data/service_sizes.tsv) of the **single**
observed ×4 trace per layout predicts 182 / 275 ms before any fixed
residual, against 140 / 141 measured. Even the producer component
alone is far off. We retain that miss, including the [initial version](data/service.tsv)
which omitted non-primary ready bytes. Replacing those placeholders with
independently [decoded sizes](data/lengths.tsv) fixes the accounting,
not the poor transfer. No guard was used to refit ×1.

At the frozen discount, the [one-point pressure grid](data/pressure.tsv)
first clears 10% on ×1 with a 12% reduction in scanner service in both
layouts if residuals persist. Even evaporating every residual except
measured drop still needs 2% / 1%. No such reduction has been established.
A targeted worker change could conceivably help the scanner through
shared pressure. This design adds wider stores and suffix loads, with
no evidence of that benefit. We did not alter the serial path.
