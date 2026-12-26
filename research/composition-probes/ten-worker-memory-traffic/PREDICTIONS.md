# The page tape kept apart, and what the decoder moves through memory: one registered i9 run

`bench-ten-worker-memory-traffic-i9`, frozen on 26 December 2026 before any i9 measurement of either source.
This replaces the first registration in this pull request (head `edb29e8a`), which never ran and has no data.
[What changed and why](#what-changed-from-the-first-registration) is at the end. The predictions and the four
outcomes are the first registration's, unchanged.

## Questions

1. **Does A2 make the call faster?** Public Rust `decode_parallel` into a fresh output, Wikidata x4 (838,800,784
   bytes), 10 threads, any CPU of the i9-10900K.
2. **What does the decoder move through memory now?** Reads and writes at the memory controller during that call,
   for the v0.5.38 tag, for the master A2 applies to, and for A2. The last such figure, 3.46 GB, is v0.5.35's.
   This answer stands whatever happens to A2.

## The arms

| name | source |
|---|---|
| `base` | `a60552acc7de`, master just after the 0.5.38 release |
| `A2` | the same with [a2.patch](a2.patch), sha256 `0cae03152ac0…`, whose `src/` is git tree `8bb9be9a3aed…` (over its files, sha256 `cee5b79c9cf2…`) |
| `v0.5.38` | the release tag, `d89d109f5d5f` |

**`base` is not 0.5.38.** It also has #4027, which gives the streaming reader the front that writes Open's first pass
and changes four lines of `placed/contiguous.rs`. A2 is judged against `base` only. The tag is there so that
"0.5.38's traffic" is measured on 0.5.38.

A2 gives a captured block's page tape its own allocation instead of the buffer that other blocks swap with their
decoder's, and lets a block of at most 65,536 rows copy its rows out instead of handing over a block-sized buffer. On
x4 at ten workers this removes 133.65 of the 153.62 MB that are zeroed only to be written again ([LEDGER.md](LEDGER.md)).
It is safe Rust, and the kernels are the same: the disassembly of the five hot functions has equal instruction counts.

## The run

Every call is a new process, after a 2 s pause and 100 ms with all CPUs spinning, as in the release bench. The clock stops
before the output is freed. All outputs are hashed first, every build, arm and file, outside the timing.

| phase | cell | arms | paired rounds |
|---|---|---|---:|
| time | x4, 10 threads, default build | base, A2 | 96 |
| time | x4, 10 threads, branches kept inside 32-byte lines (`jcc32`) | base, A2 | 96 |
| time | text (55.6 MB) | base, A2 | 96 |
| time | x1; `random`; `records`; `runs`; `pattern` | base, A2 | 48 each |
| time | 3,532 distinct Wikidata blocks (2.67 GB) | base, A2 | 24 |
| time | x4, 8 threads, diagnostic | base | 12 |
| memory controller, with the time of the same call | x4, 10 threads | base, A2, v0.5.38 | 24 |
| memory controller, diagnostic | x4, 8 threads | base | 6 |
| core counters, four groups, diagnostic | x4, 10 threads | base, A2 | 6 each |

Guards run at 10 threads in the default build. The time cells are interleaved round by round, so drift falls on all of
them alike, and the two arms of a pair run one after the other in alternating order. One whole round is run first and
thrown away. [plan.py](plan.py) holds this table for the runner and the scorer both. About 1,200 calls, 65 minutes, one attempt, no repeat.

### Why 96 rounds

[power.py](power.py) takes the spread of paired rounds from the thirteen earlier pairs of arms measured this way on the i9
([data/power.md](data/power.md)): the standard deviation is 3.0% pooled and 4.3% at worst.

| paired rounds | 95% half-width | chance to read a true 0.978 below 0.990 | chance to read a true 0.990 below 1 |
|---:|---:|---:|---:|
| 12, as first registered | 1.93% | 24% | 18% |
| 48 | 0.88% | 78% | 62% |
| **96** | **0.62%** | **97%** | **89%** |

At the worst spread, 96 rounds give 77% and 61%. Text needs as many: over 6 rounds its interval would have been about 5% wide
each way, so its limit of 1.020 would have failed by noise alone.

## Predictions

| quantity | prediction | range |
|---|---|---|
| `base`, x4, median | 126 ms | 120 to 132 |
| `base`, x4, memory traffic | 3.15 GB | 2.70 to 3.60 |
| `A2 / base`, x4 wall, each layout | 0.978 | 0.955 to 0.998 |
| `A2 - base`, x4 memory traffic | -110 MB | -260 to +10 |
| `A2 - base`, x4 user time over all cores | -25 ms | -50 to -5 |
| `A2 / base`, x4 peak memory | at most 1.00 | 0.97 to 1.02 |
| `A2 / base`, text wall | 1.000 | 0.985 to 1.015 |
| added now: `v0.5.38 - base`, x4 memory traffic | 0 MB | -60 to +60 |
| added now: `A2 / base`, x1 and distinct wall | 0.985 | 0.960 to 1.005 |
| added now: `A2 / base`, the other four guards | 1.000 | 0.980 to 1.020 |

**0.978 is the hopeful end.** The zeroing it removes is 13.4 MB a worker, which at 10 to 15 GB/s is 0.9 to 1.3 ms of a 126 ms
call, or 0.990 to 0.993. The rest of the 2.2% has to come from relief of the shared cache and the memory bus, which only this run can show.

## The rule

[score.py](score.py) applies all of it. **The run is `INVALID`, and nothing is read, unless:**

- each build, arm and file has exactly one verification, with the registered length and digest. A missing x1 record fails
  like a wrong one;
- every registered cell of the time and memory-controller phases has all its arms in at least five sixths of its rounds, x1
  included, no round twice, and no cell that is not registered;
- no timed decode failed, and each returned the registered length, its CPU time and its peak memory;
- each memory-controller count is a finite number above zero in a unit the scorer knows, with an enabled percentage of at
  least 99. An empty or missing one of these fails;
- the machine reported 0 kB of `AnonHugePages` before the run with huge pages not always on, and every process reported
  0 kB of its own with its output still held. A process that could not read its value fails.

`run.sh` checks the counters, the CPUs and the machine's huge pages before it measures anything, and stops if they are not
right. A core-counter group that cannot be read is named and left out: it decides nothing.

**The outcome of the comparison** (default build, x4; intervals are 95%, Student t on paired log ratios or paired differences):

- `STOP` if the wall ratio lies wholly above 1.005, or median peak memory above 1.020, or text wholly above 1.020;
- `ADOPT_CANDIDATE` if the wall interval ends below 0.990, the traffic interval ends below -25 MB (or at most +25 MB when
  wall ends below 0.975), and text ends at or below 1.020;
- `TRAFFIC_ONLY` if traffic ends below -25 MB but wall is not resolved below 0.990;
- `TIME_ONLY` if wall ends below 0.990 and the traffic interval reaches into [-25, +25] MB, with text as above;
- `STOP` otherwise.

**Whether it may ship** is a second reading, by [PERFORMANCE-POLICY](../../../docs/team/PERFORMANCE-POLICY.md) section 2,
which asks for a gain beyond noise and not for one of 1%. **This reading alone decides shipping.** The outcome above says how
the mechanism did against its forecast, so it can be `STOP` where this is `PASS`: with a faster call and more traffic, say, or
peak memory between 1.02 and 1.10. Both are reported:

- `OWNER` if any Wikidata cell, in either layout, lies wholly above 1; or another file lies wholly above 1 with an estimate
  over 1.015; or peak memory is over 1.10 of the base's anywhere. Louis decides then;
- `NO_GAIN` if x4 in the default build does not end below 1, or the `jcc32` estimate is not below 1;
- `PASS` otherwise.

`PASS` lets the production change go on to its ordinary gates: review, CI and CI's own bench. It merges nothing. Under any
other reading it stays unmerged. With five small guards, one of them can cross its line by chance about one run in ten;
that brings the decision to Louis and is not explained away.

## What changed from the first registration

| before | now |
|---|---|
| 12 paired rounds; a 24% chance to resolve the predicted gain | 96 |
| no pause between calls; without one, unpinned pairs have spread up to four times as wide (`docs/notebook/2026-12-17-settle-zero-verdict.md`) | 2 s, and the pre-spin |
| six timed x1 pairs promised, none run | 48 run and required |
| a missing x1 verification passed | fails |
| a missing enabled percentage was read as 100 | fails |
| a memory-controller count with no unit, or of zero, was accepted | fails, and stops the recipe before it measures |
| the huge-page gate was written and not checked | checked for the machine and in every process |
| `base` called 0.5.38 | named for what it is; the tag is a third arm in the memory-controller phase |
| one code layout | two |
| text "if present"; no other guard | text required, with four more files and the distinct blocks |
| `run.sh` alone, no recipe or bundle | a recipe that always bundles, with the machine code checked |
| a2.patch of 14 added lines beside the old arguments | the production form: the old arguments are gone, same mechanism, 2,518.8 M against 2,519.4 M instructions on x1 |
