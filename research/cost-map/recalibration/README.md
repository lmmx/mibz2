# Recalibrating the performance model after a release

A price is a measurement of one release's code. When a release changes that code, or how it is built,
the price lapses. This folder finds what lapsed, counts the new code's work, and measures on the i9
only what has to be measured again. It decides nothing in production.

The [v0.5.42 planner and diagnostic](../demand/README.md) consume this release
account. Its extra user-only counter passes cannot be published through this
procedure. A release ledger and a reviewed predictive price have different scopes.

## After a release

| step | command | needs |
|---|---|---|
| 1. count the work | `just recalibrate-ledger vX.Y.Z` | any Linux x86-64 with AVX2, Valgrind; about 1.5 minutes on four CPUs |
| 2. find what lapsed | `just recalibrate-plan vX.Y.Z` | git and the tags |
| 3. commit the ledger, then queue the row that step 2 prints, if it prints one | [OPERATIONS.md](../../../frontier/OPERATIONS.md#workstation-recipes-one-tarball-back) | the ledger on master first: the recipe's CI check reads it |
| 4. publish the returned run | `just recalibrate-publish BUNDLE "<evidence path>@<commit>"` | the bundle, unpacked: `BUNDLE` is its folder |

Everything published is in [`../calibrations/`](../calibrations/)`vX.Y.Z/`, one folder a release, and no
file there is rewritten. Older folders are history: they are compared with, never relabelled.
`recalibrate.py status` lists them.

## What lapses, and on what evidence

- **Prices and stage timings** lapse by provenance. A ledger names the source files that each stage's
  executed code came from, with functions inlined into it and files it includes, such as assembly. If one
  of them differs between the calibrated commit and the release, or the default features, dependencies,
  profiles, build script or toolchain do, the stage's price has lapsed. A changed file that no stage lists
  lapses every stage, tests apart: it is compiled in, and what it steers is not known. So does a file of
  `other_overhead`'s, on that route: allocation, routing and scheduling move other stages' costs, and a page
  fault is in no ledger. This errs towards measuring: a comment in `open.rs` counts as a change.
- **Counts** lapse where two ledgers differ by more than chance: 1% at one thread, 10% where threads share
  the blocks out. A stage whose work changed has lost its price too, whatever its files say. `plan` refuses
  a release that has no ledger.
- **A run is asked for** by route. A route is measured again when a lapsed stage took at least 1% of its
  processor time. The other routes keep the calibration of the release that measured them, under that
  release's name.

## The ledger

Input counts (`counts.rs`: symbols, records, rows, strips, bytes) belong to the file and are the same for
every release. The rest is the release's own build under Callgrind: instructions, reads, writes, and the
misses of a simulated i9 first and second level, by stage and by route. At one thread the decoder's counts
repeat exactly. At ten, which loop makes a block's front depends on which thread is free, so a count is the
range of two runs. The ledger's build states a ten-core machine to the decoder (`--cfg recal_machine`), so
that a small machine takes the route the i9 would.

## The physical run

`bench-recalibrate-model-i9 TARGET REFERENCE MODES` samples the unmodified release. No counters are patched
in, so a new release needs no new harness. `perf` stops the program 4,000 times a second on each thread;
`addr2line` gives the functions inlined at that address, and `stages.py` turns the innermost one it knows
into a stage. If over 1% of a route falls in code that `stages.py` has no rule for, the run records nothing.

1. The calibration file's walls are timed without sampling, in rotation with sampled runs.
2. A stage's price is its processor time over its count. The kernel's share of it, mostly first touches of
   fresh pages, is priced by the output byte.
3. `predictions.json` is written: the walls of two files from another Wikidata dump, from those prices and
   their counts.
4. Only then are those files timed. The two clocks are compared, and a wall before its prediction voids the run.
5. The reference, 0.5.33, is sampled too. Its stages were measured in December by counters read inside the
   decoder, so this tests the sampling itself.

`memory` has no December counters, so its split rests on the other routes' agreement.

Unless that verdict is `AGREES`, the calibration is marked `provisional`, and it is never the page's default.
The run stops at once without the hardware counters. It is void if `perf` could not see the kernel, or lost over 1% of the
samples of the release or of the reference. `publish` refuses a
machine other than the i9-10900K, or one without the hardware counters.

### The rule and the first i9 run

The rule for step 5, `callers`, was fixed on 31 December 2026 after the first i9 run and before the second:

- Every group's share must be within 2 points of the counters', above or below, in every route the run was to
  sample. A route with no samples is `NOT_CHECKED`, not agreement.
- Time in libc counts for the stage that called it, found by unwinding the sample's stack past the standard
  library. What no stage was seen to call stays `libc`, and may be 2 points at most.
- Spelling, RLE1 and CRC are compared apart in `one` and `whole`, and their sum as well. In `stream`
  December read them together, so only their sum is checked.
- The reference frees its output inside a window in `one` and `whole`, as `other`. December's window held that
  too, in six of its seven repetitions: `other_overhead` was 3.4% and 4.7% of the cycles in those, and 0.9%
  and 1.7% in the first. The release being priced is not timed freeing anything.

Two points is a wide band for a small stage. `magic_scan` could be off by its whole size and pass, so
`AGREES` speaks for the large stages only.

The rule before it, `libc-allowance`, was fixed before any i9 run. It left libc's samples uncredited and let
groups fall short by libc's share plus 2 points, with libc at most 6%. The first run,
`recalibrate-model/run-20261231T050523Z` (evidence commit `b1239a71`), recorded `PROVISIONAL` by it, and that
verdict stands. `one` and `stream` agreed. In `whole`, 0.5.33 had 19.7% of its cycles in libc and spelling was
15 points short: `Program::spell` copies with `memcpy`, inside December's bracket for spelling. The run is not
published here. Its samples do not hold the stacks, so the new rule cannot be put to them.

For the same table of shares, every limit in `callers` is as tight as `libc-allowance`'s or tighter, and the
counters are the same medians. The samples are not filed the same way, though: `libc-allowance` was applied
with libc's time uncredited, and by that reading a run with the first run's 19.7% of libc in `whole` would
still fail. What changed is the instrument, in two ways: libc's time is credited to its caller, and the
reference frees its output while it is sampled.

### The second i9 run

`recalibrate-model/run-20261231T065538Z` (evidence commit `36d3fc91`) recorded `AGREES` by `callers`, and is
published in [`../calibrations/v0.5.41/`](../calibrations/v0.5.41/). The widest differences from December's
counters were 1.1 points in `one` (chase or walk), 1.4 in `whole` (pass 1) and 1.3 in `stream` (Huffman).

Read by `libc-allowance`, with libc's time uncredited and the freeing left out, the same samples would again
have been `DIFFERS`: `one` and `stream` agree, and `whole` has 19.7% in libc with spelling, RLE1 and CRC
15.1 points short. The two runs agree about the decoder. What turned the verdict is the crediting.

The held-out walls were missed by 8.3% on average, and by as much as 19.2%: at ten threads every one of the six
was predicted too fast, `c02` by 19.0% in `whole` and 19.2% in `memory`. The first run missed them alike (19.4%
and 21.2%), so this is the model's error rather than noise. At one thread the misses were under 0.5%.

## What the figures say

- `calibration.json` reproduces its own file's wall by construction. That is no evidence of accuracy.
- `validation.json` holds the held-out errors, beside those of assuming the same speed for every file. It
  covers other data of the same kind, on the same release, machine and day. It says nothing of text, or of how a
  change to the decoder would do.
- It is held-out validation, not an independent replication.
- `plan.py` still prices with the 17 older entries of [`price-provenance.json`](../price-provenance.json). This
  workflow does not refresh those: they stay stale until `plan.py` is moved to the calibrations here.
- Prices are averages over a file. They do not say what a stage would cost if another were removed.

## Changing it

`stages.py` and `plan.json` are hashed into every run and ledger. A new source file in the decoder usually
needs a rule in `stages.py`; the ledger command refuses, and says so, until it has one.
Tests: `python3 -B research/cost-map/recalibration/test_recalibration.py`.
