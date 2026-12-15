# One paired gap per live band

Investigation `decoder-composition--paired-gap-endpoint`, mechanism
`open-paired-gap-single-predecessor`. 15 December 2026. Frozen before
collecting any deciding i9 data. One atomic diagnostic, `bench-paired-gap-endpoint`,
expect=15m, single 900 s limit inclusive of setup, never repeated. No default
change or release qualification.

## Prediction and decision

The map identifying the two orders of gaps stays fixed on every strict step.
It eliminates list updates even across alternating winners. It requires an
extra dependent read on one side, and equal widths change the map. I predict
a cheaper real endpoint, with a smaller or undetectable improvement at nine
workers. Reject the proposed saving if the interval on that endpoint rules
it out. Abandon this layout if it clearly costs time end to end.

Primary is the geometric mean paired time ratio of the new and stock narrow
endpoints on the i9, summing *in situ* elapsed nanoseconds from entering the
narrow constructor with real strips to returning cursors, bands and spelling
for all 233 calls, one copy of Wikidata. The real public consumer runs on
the result. A forced one-worker pool plus its caller shares an affinity mask
of the first logical CPU on each of two physical cores. No pin within that
mask. Each arm gets its own process and a matched Instant timer around every
call. No replays, supplied strips, or counter subtraction. This isolates the
local premise. All 233 calls must succeed and total 755021 strips, 209697662
rows, 1802974 nodes, 2668970 steps and 26567581 retained rows.

Transfer is a second pair of entirely uninstrumented binaries on four
concatenated copies, stock public parallel_in_memory at 10 threads, 9 workers
+ caller, unrestricted 10 cores / 20 CPUs. Both comparisons start with
compressed input already resident. Wall is constructor through EOF and drop,
borrowing and consuming the whole output, with all normal CRC, pool, choice
and fallback costs inside. Exclude staging, process start, reference read,
telemetry handshakes and two outside-clock full byte comparisons (one before
and one after). Timed run checks length, loans and error-free completion,
black-boxes every loan. Report maximum RSS of whole processes including both
checks, whole-process CPU and timed cycles, instructions, LLC misses and
cycles/reference cycles. No comparison to a pre-compact historical reader.

Each comparison has 24 independently shuffled pairs, seed 15122026 plus
cell index (0 endpoint, 1 transfer), Random(seed*1000 + round), zero-based.
Two-sided 95% paired log t intervals, 23 df, critical 2.069. Treat as
development evidence. Test the primary upper limit below 1 first. If so
test transfer wall upper below 1. Only both plus upper RSS ratio <=1.05
advance this layout to separate adoption testing. A convincing local result
without transfer motivates removing the remaining dependent read or combining
work before testing again. Report both even if inconclusive. No early
stopping, omitted samples, tuning, or substitution of the VM score. If wall
harm is supported, leave this layout in research even if primary succeeds.

Guard the exact source, host, compiler, input and executable identities,
ordering, successful exits, loan counts, endpoints, bytes and checks.
Require natural positive timed counters at >=95% running, paired geometric
mean clock ratio within [0.98,1.02] and the last/first half geometric mean
of each stock primary metric within [0.90,1.10]. Missing or failed guards
give no decision. Preserve the first attempt, diagnose, recover only its
existing evidence. These are two different cells. Neither the elapsed sum
nor its improvement can be added to a wall measurement.


## Rehearsal correction before freezing the source pin

Use VmHWM from /proc/self/status read inside the actual comparison child
after the second verification as peak resident KiB. Report wait4 as a separate
diagnostic. In the first VM drill the latter was 77004 KiB in **all** processes.
Spawning the same grep with a 64 MiB allocation in Python changed wait4 from
17024 to 82348 KiB with the child's VmHWM staying at 916 KiB. A maximum
including pre-exec launcher pages could hide a regression. The endpoint
metric, transfer condition and 1.05 guard are unchanged. All VM runs are
engineering checks. No deciding data have been seen.
