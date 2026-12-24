# One first-toucher for each 2 MiB output extent

Investigation `decoder-composition--owned-huge-first-touch`, 24 December 2026. Research only: nothing in
`src/`, the queue or a release changes. Decoder source `da34a725` (the v0.5.35 kernels), staged by `stage.py`.
All timings are from a 4-vCPU VM with the direct route forced at 4 workers. **There is no i9 result.**

**Verdict: STOP, by the rule frozen in [PREDICTIONS.md](PREDICTIONS.md).** The mechanism is real and the
fastest arm passed the speed rule. It failed the fragmented-memory gate, and the arm that passed that gate
lost about half the gain to its own guard.

## Why huge pages have been buying less than they should

The direct route hands blocks of about 900 KB to workers in output order, so neighbouring workers write
into the same 2 MiB extent at almost the same time. With `MADV_HUGEPAGE` each of them faults, and the kernel
gives each its own zeroed 2 MiB before it checks who was first. All but one are thrown away. In `fill.c`,
which has no decoder in it, 400 extents took 1,127 to 1,187 faults unpaced and 569 to 643 at a decode-like pace.
With one owner an extent they take 418 to 421.

## The arms

| arm | what it does |
|---|---|
| P | shipped, held to 4 KiB faults on the output as on the i9 (this VM would use 16 KiB folios; arm V) |
| H | advises the aligned interior of the output |
| O | H, and the first worker to claim an extent touches it while others spin |
| R | H, and ownership is decided under the pool's lock; a worker whose first extent is not ready plans another block instead of waiting |
| G | R, and after slow touches have cost 4 ms the unassigned rest returns to 4 KiB pages |
| A | G, advised only if `/proc/buddyinfo` lists enough free 2 MiB blocks for 1.25 x the reservation |

## Whole call, ratio to P

16 paired, rotated rounds a cell, one fresh process a call. Null copies of P read 0.992 to 1.010.

| arm | x4, default | distinct, default | x4, aligned | distinct, aligned |
|---|---|---|---|---|
| H | 0.977 [0.924, 1.033] | 0.984 [0.948, 1.022] | 0.946 [0.924, 0.968] | 0.940 [0.915, 0.966] |
| O, round 1 | 0.943 [0.903, 0.985] | 0.944 [0.917, 0.971] | 0.931 [0.898, 0.966] | 0.931 [0.898, 0.965] |
| **R** | **0.875 [0.850, 0.900]** | **0.927 [0.893, 0.963]** | **0.893 [0.874, 0.913]** | **0.920 [0.903, 0.937]** |
| A | 0.944 [0.889, 1.002] | 0.987 [0.939, 1.036] | 0.940 [0.906, 0.975] | 0.938 [0.892, 0.987] |

R's system CPU on x4 falls from 309 to 126 ms (default build). O spent 66 ms of CPU a call waiting; R spends under 1.
Peak memory is 2 to 4 MB higher. Freeing the output, outside the call, falls from 20-30 ms to 2.

## Fragmented memory

`frag.c` leaves no free 2 MiB block, and is run again before every call because one compaction repairs memory
for the next. Eight rounds, x4. Limits: ratio 1.05, slowest call 1.25 x P's median.

| arm | ratio | slowest call | |
|---|--:|--:|---|
| R | 1.159 | 1.53 | fails |
| G | 1.104 | 1.39 | fails: the stalls already in flight are paid before the guard acts |
| A | 1.023 | 1.09 | passes: never advised |

A then had to match R when memory is not fragmented, within 0.98 to 1.02. It read 1.055 [0.994, 1.120] and
missed the speed rule in the default build. The admission probe accepted all 64 calls. The guard it kept from G
gave up in 59 of them, because an ordinary contended first touch here is close to its 0.5 ms allowance.

## What this does and does not say

- R without a guard, admitted by free blocks, was **not timed**. The two passing halves suggest it, but the
  frozen text allowed no further guard variant, and a rule written after seeing these rows would not be a test.
- Two earlier ways of supplying pages gained on this kind of VM and not on the i9 (#3871, #3884). The i9 has
  256 KiB of L2 and 20 MB of L3 against 2 MiB and 260 MB here, so zeroing 2 MiB at a time may push out more.
- Not done: small outputs, damaged input, locked (uncompactable) memory, a safety review.
- `bench-direct-output-hugetlb-i9` (#3703), reviewed and never run, tests arm H on v0.5.33. On these rows H
  understates what huge pages can do, so a null there would not settle the question.

## Owner decision and reopening condition

On 24 December 2026, after this result, the owner kept the STOP and ruled out i9 time for this design as it stands.
A distinct repair is eligible only if it

1. explains and removes the 16% loss on fragmented memory,
2. passes a new, preregistered, held-out VM screen that includes fragmentation, and
3. has a justified whole-call budget on the i9 beyond the measured ceiling on first-touch contention.

Admission by free blocks without the reactive guard is a candidate for 1. It has not been screened, so 2 is open. It does not
meet 3 today. On the i9 (`docs/journal/2026-12-23-contended-first-touch.md`) contention costs at most 2.4 to 3.2 ms
of a 143.6 ms call, and all first touch on the critical path 12.5 ms (8.7%). R removed 59% of system CPU on
x4 here. The same share of 12.5 ms would be 7.4 ms, about 5%, but that carries a VM share over to a machine where two
such gains did not transfer, and nobody has priced zeroing 2 MiB pages on the i9. That is a projection, not a budget.
The investigation therefore ends here with no run registered.

## Reproduce

`stage.py OUT`, build `--example owned`, then `screen.py` and `fragmented.py`. Corpora are the pinned x4 and the
first 1,200 distinct blocks (SHA-256 `0b820d14…`, `7a5e6d1c…`). Every arm's output equalled one-thread `decode`
on both; G was checked on x4 only. Raw rows are in `results/`: files without `r1` or `r2` are the first round.
