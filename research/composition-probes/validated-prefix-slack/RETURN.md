# When advancing the worker advances the reader

The two [paired reductions](PAIRED.md) frozen at 233429e3e and
0a92e264b, landed in [#3089](https://github.com/lmmx/mibz2/pull/3089)
before dispatch, applied to [the returned i9 comparison](../tour-release/README.md).
New evidence, no new submission. The original sentinel STOP stands.
The queue holder owns the primary decision and retirement.

## Verification and scope

Started, evidence and ended receipts under
[bench-tour-release/20261212T160140Z-392771e38d84](https://github.com/lmmx/mibz2/tree/9003c145c1278d2b948370adb93a88774e99f41b/receipts/bench-tour-release/20261212T160140Z-392771e38d84).
Start 16:01:40, exit 0 at 16:03:27 UTC. SHA-256 and 2,828,044 bytes
match the receipt and sidecar at the verified snapshot. The recorded
commit, host pin and independent review 6313851803 on #3078 agree.
Byte-identical score with the measured code. Four validation cells,
48 untraced samples, 16 trace files, 12 optional counter rows.
Every traced cell has 1,724 jobs, the same 932 marked places and
eight workers. All paired identities and reversals pass. The four
traced-to-untraced wall ratios span 0.9976–1.0099.

The repetition of the original discrepancy and the unmasking test
both pass. Twelve paired rounds, ms except process CPU in core-ms.
Brackets give sorted positions 3 and 10 of the paired quantity.

| Source | Control wall | Tour wall | Wall saved | CPU saved |
|---|---:|---:|---:|---:|
| Live | 157.116 | 155.648 | 1.273 [0.648, 2.122] | 145 [130, 150] |
| Recorded | 143.647 | 128.570 | 14.969 [12.676, 16.369] | 115 [90, 120] |

Paired interaction **14.357 [11.066, 14.799] ms**, positive in all
12 rounds. The contrast uses each round's two savings. For the
[old accounting question](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1359-physical-exposure.md),
the median paired CPU saving less eight times the wall saving is
121.99 core-ms live and −6.50 with recorded symbols. The latter
can be negative because process CPU includes non-workers and is
quantised in 10 ms ticks. The expression alone cannot identify idle time.

## Where the difference went

Four **separate** trace pairs per source. Here the sign is tour minus
control. These medians do not have to add. Elapsed spans summed over
workers can exceed wall time. Runnable wait overlaps other intervals.

| Measured change, ms | Live | Recorded |
|---|---:|---:|
| Worker CPU, core-ms | −138.727 | −119.875 |
| Elapsed DecodeStart to DecodeEnd, summed | −142.000 | −119.965 |
| All receive intervals, summed | +137.194 | +3.634 |
| Of which pre-final, no issued job pending | +103.156 | +2.749 |
| Of which issued job pending | +33.992 | +0.831 |
| Worker runnable wait, summed | −0.008 | +0.021 |
| Scanner slot waits | −0.519 | −14.486 |
| Last issue | −0.722 | −14.542 |
| Caller wait while requested job in service | +0.509 | −18.070 |
| Fold spans | −1.302 | +3.659 |
| Last folded output | −1.359 | −14.827 |
| Last issue to return | −0.514 | −0.289 |
| Return | −1.266 | −14.820 |

Workers reach their next receive sooner. With the live source most
of that extra interval has no issued work available. The rest can
include job lock, issue-to-enqueue gap, wakeup or contention. No
runnable-wait flag. The caller can be waiting for service even while
the *next* job is scarce. With recorded symbols the scanner waits
for ordered credit instead. Slot waits shrink along with completion.
A long scanner wait can be an effect of downstream service.
Neither fold nor slot time meets the frozen live consumer criterion.

At the four 431-block boundaries, median advances in last issue
are 0.387, 0.690, 0.726, 0.722 live and 1.532, 5.944, 10.115, 14.542
recorded. Corresponding advances in folded output are 0.722, 0.869,
1.307, 1.359 and 1.930, 6.242, 10.484, 14.827. The live discrepancy
is already visible before the final drain.

The three separate repeated controller measurements show **more**
traffic with the tour in all six comparisons. Paired excess in GB
per decode is 0.473, 0.350, 0.338 live and 0.508, 0.684, 0.577
recorded. This weakens a simple traffic-only explanation. No
inference of saturation or a hardware idle counter. Replay changes
the source representation, service demand and competition as well as
availability. It skips paid acquisition and scan validation. Even
128.570 ms is 44.690 ms above 83.880 ms, the 10 GB/s destination.

## Follow the marked operation through the joins

The rest of this note uses **control minus tour**. In each worker
the post interval runs from OpenPass1End to InvertEnd on those 932
jobs. It includes other inverse work. Never equate its elapsed span
with CPU or a direct measure of the walk. The bounds cover worker
predecessor choices with the specified max-join shares held fixed.
They are exact for these conventions only.

| Round | Live return Δ | Live post sum Δ | Live terminal post range | Replay return Δ | Replay post sum Δ | Replay terminal post range |
|---:|---:|---:|---:|---:|---:|---:|
| 13 | 2.155 | 156.399 | 0.864 to 1.263 | 7.677 | 118.292 | -2.633 to 24.491 |
| 14 | 2.589 | 157.502 | 0.732 to 2.074 | 14.039 | 139.255 | 13.883 to 21.320 |
| 15 | -9.177 | 146.410 | 0.429 to 0.919 | 15.602 | 149.699 | 14.744 to 22.065 |
| 16 | 0.376 | 144.303 | 1.124 to 2.358 | 15.623 | 146.573 | 13.085 to 25.298 |

Live, 151.405 ms fewer summed marked spans contribute **1.044 ms**
under symmetric predecessor sharing and **1.023 ms** with anonymous
FIFO capacity. The symmetric split sends a median 0.458 ms via the
caller join, 0.563 ms via worker reuse. In round 15 the tour loses
9.177 ms despite a positive marked contribution. The scanner term
is −8.526 ms and input −0.957 ms that round. Keep the outlier.

The 5 ms resolution criterion passes live (median width 0.862 ms,
4/4 below 5) and **fails on replay** (9.825 ms, 0/4). Withhold a
point attribution on replay. The two central conventions agree
within median absolute differences of 0.114 ms live and 0.101 ms
replayed. This agreement cannot rescue the latter miss. Even so,
in three of four pairs the replay lower endpoint exceeds the live
upper endpoint by over 10 ms. In the remaining pair the replay range
includes zero. These four pairs do not replace the wall test.

### Mechanical accounting ledger

Conditional component medians in ms, included to audit the identities.
A is the symmetric assignment convention, F the anonymous FIFO convention.
These are elapsed differences before and after propagation. No assertion
that a particular point in an unresolved interval is the true effect.
The complete per-pair files can be regenerated below.

| Term | Live A local | Live A terminal | Live F terminal | Replay A local | Replay A terminal | Replay F terminal |
|---|---:|---:|---:|---:|---:|---:|
| assignment | 0.0000 | -0.0085 | — | 0.0000 | 0.0786 | — |
| dispatch | -21.3473 | -0.1551 | -0.1369 | -0.4693 | -0.0471 | -0.0643 |
| fold | 1.3022 | -0.0007 | -0.0007 | -3.6595 | -0.2888 | -0.2974 |
| input | 0.1747 | 0.1747 | 0.1748 | 0.0000 | 0.0000 | 0.0000 |
| other | -9.9558 | -0.0379 | -0.0379 | -24.5121 | -2.9117 | -2.9146 |
| post | 151.4045 | 1.0445 | 1.0226 | 142.9139 | 17.8262 | 17.9269 |
| publish | -0.0783 | -0.0005 | -0.0005 | -0.0255 | -0.0032 | -0.0030 |
| scan | -0.1390 | -0.1206 | -0.1062 | 0.0196 | 0.0000 | -0.0000 |
| send_gap | -0.2576 | -0.2463 | -0.2460 | 0.0944 | 0.0878 | 0.0880 |
| slot_extra | 0.1811 | 0.1816 | 0.1802 | 0.1999 | 0.0003 | 0.0003 |
| tail | -0.0362 | -0.0362 | -0.0362 | -0.0070 | -0.0070 | -0.0070 |
| take_extra | 0.4641 | 0.0033 | 0.0033 | 0.1783 | 0.0071 | 0.0072 |
| turn | 0.0607 | 0.0001 | 0.0001 | 0.1185 | -0.0000 | -0.0001 |

Median caller/worker route mass at completion marks is 2.10/6.43
live and 1.52/211.95 replayed for A. For F it is 2.10/5.78 and
1.55/194.76. These are sums of the endpoint weights encountered
along the paths, neither counts of critical jobs nor milliseconds.
A long chain of worker reuse is present with either convention.
All terms sum to the observed change within 1 ns **per pair**, before
taking medians.

### Reproduce from a full checkout with the evidence commit

```sh
set -eu
p=research/composition-probes
pin=392771e38d849b5442dd2551858b40c79065a900
ev=240ee0d85d84517199fa0687b6573dbf6630fa7c
run=run-20261212T160144Z
d=$(mktemp -d)
git show "$ev:tour-release/$run.tar.gz" >"$d/trace.tgz"
echo "d9db3244b66931835b03069e240dab565d3945310d3ba8fb3fb31b738de63ca5  $d/trace.tgz" | sha256sum -c
tar xzf "$d/trace.tgz" -C "$d"
test "$(cat "$d/$run/commit.txt")" = "$pin"
git archive "$pin" "$p/tour-release" "$p/island-loans-i9/physical.py" "$p/sentinel-tour-paid/physical.py" | tar x -C "$d"
python3 -B "$d/$p/tour-release/physical.py" score "$d/$run" >"$d/score"
cmp "$d/score" "$d/$run/outcome.txt"
q="$p/validated-prefix-slack"
python3 -B "$q/test_paired.py"
python3 -B "$q/paired.py" tour "$d/$run" >"$d/assigned.json"
python3 -B "$q/paired.py" tour --fifo "$d/$run" >"$d/fifo.json"
echo "2614c658263dfc869e18de03516054e1759fc3e1396e1d7b851f3996170427f4  $d/assigned.json" | sha256sum -c
echo "296de2eac9c6da9f8650c5f5c6e5daf07551e01817977944aaa0232d4f283027  $d/fifo.json" | sha256sum -c
```
