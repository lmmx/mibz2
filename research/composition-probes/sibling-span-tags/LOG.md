# Log (append-only)

## 2026-12-24 census (plan frozen at f8dbbe40)

`census` on all 233 Open blocks, exact (every lane's code sequence equals the plain chase's; every copy's exit
asserted to be the recorder's rank plus d). `results/census-death.txt` is the plan's policy (a recording restarts
only when it dies); `census-wider.txt` also restarts when the visited span is wider, for comparison only.

| twelve lanes | link reads | spelled | copies | bytes copied |
|---|---:|---:|---:|---:|
| twins, #4010 | 0.7599 | 0.7442 | 417,288 | 21.2% |
| tags, death policy (the plan's) | 0.7009 | 0.6756 | 671,395 | 27.6% |
| tags, wider | 0.6926 | 0.6479 | 1,187,616 | 26.8% |

`price.py` (#4010's `copies()`), `10t_direct`: saved 35.50 ms, copy work 10.97, net 24.53; bar 10.58. The frozen
rule allows (35.50 - 10.58) = 24.92 ms of per-visit bookkeeping, tags/plain < 1.834; the stricter net reading
allows 13.95 ms, tags/plain < 1.467.

## 2026-12-24 screen v1 (30 blocks, 2 timed rounds, development only)

First implementation: span fields by a closure evaluated twice per rank, lane state in five arrays.
tags/plain 3.85. Of a 68.7 ms pass, the wiring took 26.7 ms (8 ns a rank, three sequential passes) and the
per-step work about 42 ms against plain's 17.4. Not a reading of the rule; the implementation is rewritten once
(pair bits computed once, branch-free run lengths; lane state packed in one word) before the full screen.

## 2026-12-24 frozen screen: STOP

`screen` (the plan's rule), all 233 blocks, one warm-up and 10 timed rounds, paired and rotated, one worker on
the 4-vCPU Xeon VM, default release build of this crate: plain 192.4 ms, tags 649.4 ms a pass;
**tags/plain 3.3766 [3.3579, 3.3899]**. Projected added cost (3.3766 - 1) x 42.64 x 0.7009 = **71.03 ms** x1 on
`10t_direct`, against 24.92 allowed by the frozen rule (13.95 by the strict reading). **STOP.**
`results/screen-vm.txt`.

## 2026-12-24 what consumed it (diagnostic, after the verdict)

`diag`, all 233 blocks, 5 timed rounds each, paired against the same plain chase:

| arm | /plain |
|---|---:|
| `bare`: the interval update alone (two field extracts, two minima, a select, one store), branch-free, span fields built outside the timer, no records | **2.005** [1.955, 2.020] |
| `nowire`: the screened kernel with the packed links built outside the timer | 3.433 [3.341, 3.540] |

The bare update by itself projects (2.005 - 1) x 42.64 x 0.7009 = 30.0 ms, above the 24.92 allowed. The plain
chase does about a dozen instructions a visit across twelve independent lanes, so it is bound by issue, not by
latency, and any per-visit state costs about as much as the step it rides on. Wiring and records add the rest.
`results/diag-vm.txt`.

The census was re-run with the rewritten span fields (lib.rs) and its output is byte-identical to
`results/census-death.txt`.
