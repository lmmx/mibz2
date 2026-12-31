# Paid comparisons and stop decision

31 December 2026, reassessed 17:20 UTC, 56 minutes into the 90-minute
budget. **Stop both schedules.** No promotion, further tuning, combined
arm or hardware request. This is a VM screen. The physical target remains
open. The useful result is a smaller live footprint on one schedule with
very little reduction in the instructions doing the decode.

## What was frozen

[Scope and stop](REGISTER.md) at `1709ff3017a`,
[queue reuse](Q-PLAN.md) at `22813be730c` and
[output reuse](OVERLAY-PLAN.md) at `ef0345b861a`. Each proposal was
priced before its paid implementation. Both predictions were on the
record before the first matched timing. No fitted timing coefficients.
Q predicted wall/CPU of 1.00/1.00. Overlay predicted 1.00/0.99 and
RSS 0.99. Text predicted 1.00/1.00. Hold both to the same rule.

Each comparison pairs the published release against one change, on the
ordinary `ab child mibz2` path with the requested parallelism. D uses
release defaults. J adds the frozen branch-boundary flags. The VM exposes
five logical CPUs under a four-CPU quota on a Xeon Platinum 8573C, with
2 MiB L2 per core. T10 here describes the call. These are oversubscribed
VM processes. The i9 has 256 KiB L2 per core.

For each proposal 326 paired rounds include 22 warmups. All 608 measured
processes per comparison are retained. Every process including every
warmup had the expected hash and length. Use the geometric mean of
candidate/control per paired round, smaller is better. The 95% intervals
resample whole adjacent balanced AB/BA groups 20,000 times. This keeps
order balance. It cannot remove longer host-state changes. These are
exploratory intervals without a multiple-testing adjustment. Medians
and both orders are retained in the summaries.

## Wikidata ×1, T10

32 measured rounds per row. Times in columns 3 and 4 are separate
medians in ms. Ratios use the paired values.

| Change | Build | Wall stock | Wall trial | Wall ratio [95%] | CPU ratio [95%] | Last byte | RSS ratio [95%] |
|---|---|---:|---:|---|---|---:|---|
| Q | D | 231.55 | 253.70 | 1.013 [0.918, 1.134] | 1.021 [0.951, 1.110] | 1.009 | 1.009 [0.995, 1.027] |
| Q | J | 239.05 | 225.85 | 1.036 [0.955, 1.132] | 1.034 [0.968, 1.105] | 1.030 | 1.009 [0.992, 1.022] |
| Overlay | D | 208.40 | 219.40 | 1.082 [0.971, 1.209] | 1.053 [0.972, 1.145] | 1.082 | 0.955 [0.941, 0.968] |
| Overlay | J | 225.15 | 206.95 | 0.905 [0.809, 1.015] | 0.932 [0.872, 0.992] | 0.920 | 0.957 [0.942, 0.973] |

Q misses the gate twice. For Overlay, J CPU clears the numerical bar
in isolation. D CPU and wall go the other way in **both** order strata
(D CPU 1.049/1.057, J 0.936/0.928). The J wall interval includes parity.
No permission to pool layouts or change the stopping rule. Overlay's
RSS reduction reproduces in both, more than forecast. Neither case
shows the required 5% reduction with an upper endpoint below 1 on
both builds. At T4 (16 rounds) Q wall D/J is 0.865/0.988, CPU
0.935/1.010. Overlay wall is 1.014/0.964, CPU 0.989/0.961. T4 does
not overturn the primary screen.

## Breadth

T10 wall ratios for every remaining input in the same order in each
column. Text has 32 rounds, the others eight.

| Input | Q D | Q J | Overlay D | Overlay J |
|---|---:|---:|---:|---:|
| text | 1.150 | 0.991 | 0.971 | 1.042 |
| Wikidata ×4 | 0.958 | 0.966 | 0.999 | 0.904 |
| distinct h06 | 0.978 | 0.885 | 0.979 | 0.998 |
| pattern | 1.208 | 1.033 | 1.034 | 1.134 |
| records | 0.924 | 0.977 | 1.046 | 0.914 |
| runs | 0.883 | 0.870 | 0.787 | 0.928 |
| random | 0.566 | 1.118 | 0.965 | 1.053 |
| onebyte | 0.978 | 1.152 | 1.068 | 0.771 |

Text has **zero** eligible blocks. Its last-byte ratios are Q D/J
1.143 [0.972, 1.344] / 0.993 [0.861, 1.149] and Overlay D/J
0.945 [0.860, 1.039] / 1.023 [0.918, 1.149]. Its CPU ratios are
1.134/1.014 and 0.956/1.030. Even this unchanged path swings widely.
The pattern CPU alarms are Q D 1.290 [1.050, 1.736] and Overlay J
1.228 [1.149, 1.294]. Random wall under Q reverses from D 0.566
[0.411, 0.762] to J 1.118 [1.061, 1.188]. Neither enters the new
route. Eight rounds give just four resampling units. Layout spillover
and scheduling are plausible. Keep the alarms and make no claim of
breadth neutrality. Nothing here establishes a physical gain or loss.

Raw [Q](results/q-runs.tsv) and [Overlay](results/overlay-runs.tsv)
rows, their [Q](results/q-summary.tsv) and
[Overlay](results/overlay-summary.tsv) intervals and [scorer](score.py)
include the held-out inputs, last byte, CPU, peak RSS and available
run-queue diagnostics. Absolute VM throughput is not used to project
the i9.
