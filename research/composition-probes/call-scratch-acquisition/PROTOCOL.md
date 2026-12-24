# Protocol: the memory a fresh `decode_parallel` call supplies to itself

Investigation `decoder-composition--call-scratch-acquisition`. Frozen before any timing of the change.
Base: master `8cc3954e` (0.5.35 plus #3628).

**Known before freezing.** The i9 priced keeping the scratch between calls at 6 to 8 ms of 138
(0.956 on x4, 0.968 on distinct; `2026-12-22-output-reuse-i9-design.md`). An exploratory oracle on this
VM (decoders and queue buffers kept, 4 KiB pages, 12 pairs) gave 0.960 / 0.923 at 4 threads and
0.948 / 0.940 at 10, on x1 / distinct c00, with wide ranges. Residency was counted before the change was
written (`results/residency-base.txt`).

**Change under test** (safe Rust, `src/placed/contiguous.rs`, `out_tail_tour/program.rs`):

1. construction's work area is supplied lazily zeroed at the block bound, not zero-filled and doubled;
2. a runt is copied into the queue instead of trading buffers with its worker;
3. the page tape has its own vector, lazily zeroed once at its bound, never grown or refilled.

**Not under test:** which blocks take which route, the fallback's T-vector (#3934 and #3932 own it), one
buffer passed from stage to stage (#3936), the front (#3940, #3925), and when scratch is released (#3912).

**Contract.** Direct route forced (`decode_direct_within`), fresh contiguous output, one call a process,
4 KiB pages (`PR_SET_THP_DISABLE`), 4 vCPU VM, 4 workers. Output hash equal in every run.

**Counts (deciding first).** Minor faults beyond the output's pages, at 4 and 10 workers.
Predicted at 10 workers: x1 0.75 of base (0.65 to 0.85), distinct 0.82 (0.72 to 0.90). STOP if x1 is above 0.90.

**Timing.** Base, candidate and a second copy of base (A/A), order rotated, at least 24 rounds, default and
JCC-32B builds. Inputs: x1; x4; distinct c00; held-out distinct c07 (not looked at before); guards text-x8,
random, records, and a two-block-window small file.

**Rule.** GO (prepare production and an i9 recipe) if on x1 the 95% interval of the paired ratio is
wholly below 1 in both builds, and no other input has a point above 1.015 with an interval excluding 1.
NULL if x1's interval contains 1 in either build: then the count result stands alone and no time is claimed.
STOP if any input is resolved slower than 1.015.

**Predicted time.** x1 0.985 (0.965 to 1.00), x4 0.995, distinct 0.99. A VM result is not an i9 result.

## Amendment 1, before the registered rounds

The first form of the change missed its count: 0.89 of base on x1 at 10 workers (predicted 0.75), 1.00 on
distinct, because a separate tape vector was added beside the old buffer. A residency count of the *first* call
showed why the queue holds 40 full-size tapes when about five programs are live: runts fill the look-ahead
window, each taking a recycled buffer, so in time every buffer is given a tape. Items 2 and 3 become:

2. a block of fewer than 65,536 rows is queued in a small buffer of its own and never takes a recycled one;
3. the tape stays in the queue buffer, replaced (not grown) by a lazily zeroed one at the full bound.

Seen before this amendment: three unpaired runs a cell of both forms, and a six-round smoke run of the harness
on w03, records and random. Its rows are not used. The rule, inputs and predictions stand; the small file
is w03 (47 blocks). 48 rounds on x1 and w03, 24 on the rest.

## Verdict of the first rule, and amendment 2 (a new question, frozen before its rounds)

By the rule above: **NULL** on time. x1's interval contains 1 in both builds; its A/A is as wide. No input
was resolved slower. The counts hold: 0.73 to 0.75 of base on x1 and x4, 0.85 to 0.88 on distinct blocks.
The one-megabyte file w03 was resolved faster in both builds (0.957, 0.967), which the rule did not ask about.

**New question.** This memory is a fixed cost of a call, so its share grows as the file shrinks. Does the
saving show on small files from blocks not used so far? Inputs h2 to h6: the first 20 blocks found in chunks c02 to
c06 of the dated dump. 48 rounds each, 4 workers, both builds, same three arms.
**Rule.** SMALL-FILE GAIN if the geometric mean over the five files has its 95% interval below 1 in both
builds, the A/A's interval contains 1, and no file's point is above 1.01. Otherwise NULL and STOP.
**Predicted.** 0.965 (0.94 to 0.985).
