# Queue reuse stops at the first screen

Forecast 90b1511a, implementation and raw evidence da27af1a. This result
keeps 139e39d3 as the sole checkpoint. The change redirects temporary
writes to dead storage on an already claimed slice. It removes real work,
but the measured directions disagree. Do not carry E1 forward.

| Fresh W4 | D paired ratio [95%] | J paired ratio [95%] |
|---|---|---|
| wiki, 12 | 0.929 [0.786, 1.069] | 1.123 [0.895, 1.368] |
| h06, 8 | 1.042 [0.941, 1.315] | 0.909 [0.827, 1.478] |

No threshold changed and no samples excluded. On wiki CPU tick ratios
were 0.925 and 1.094. Peak KiB ratios were 0.998 and 1.000. VM-wide
steal over the **entire process** including the byte verifier had a
median of 195 vs 198 ticks D and 175.5 vs 195.5 J, at 100 Hz across
five CPUs. Neither subtract it from worker wall nor interpret this
difference as evidence of a layout effect. The foreseen 1.5% signal
is well inside the noise. D and J library branch counts crossing or
ending at 32-byte boundaries are 3045/0 base and 3035/0 E1. Including
generic Rust names and counting only direct jumps gives 3146/0 and 3118/0.
The observer, objdump and timed executables are separate.

[Counts](evidence/E1-counts.txt) are from a diagnostic build. On ×4
it exercised 749 of 928 joined jobs, 85,291,184 visits. Replaying the
exact release page and LONG crossing guards on those same pages finds
29,056,515 evacuated codes, 34.1% of the visits. The arm avoids about
116.23 MB of logical reads and writes, and relocates a further 170.58 MB
of initial tape stores. The latter remain paid. No measured DRAM credit.
The extra checks in the diagnostic can shift the claim split, and it
does **not** supply that split for the timing binaries. Even using
116.23 MB at 15 GB/s of local bandwidth per worker buys only 7.75 CPU ms
from the avoided copy. This avenue needs a reduction in issued visits
or work on all codes. Increasing the queue or waiting for a direct
claim is unjustified.

All 124 calls matched every output byte, including single observations
on ×4, text, records, pattern, random, runs, onebyte, native, sequential,
stream and in-memory paths. Single observations check correctness only.
[108 case/API pairs](evidence/E1-errors.tsv) matched full errors,
any reader prefix, output and fallback bit in all four executions each.
The first generator assertion stopped before a call because the first
member begins with a 13-byte block. The recorded fixture skips that
block and uses the next three. No result was dropped. Release checks on
the original input are preserved in the timing grid. No safety waiver
or new unchecked access. The existing helper's preconditions are those
of the existing direct call. The queue borrows end synchronously and
cannot escape, including on failure. The arm delays the pool return
shown in the original method comment. At most one full queue is live
per worker. No memory-abort fix is mixed in (separate live claim
`decoder-composition--exact-capacity-read`).

The new candidate to price is **bulk** wiring that can skip successor
visits on intervals by reusing already resolved links. It must establish
that such intervals are frequent before paying to find them. The biggest
risk is that the apparent savings from supplying the groups disappear
when extracting individual suffixes, as in #4005. A different successor
would have to remove ordinary single-code work even when no such interval
exists.
