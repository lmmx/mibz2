# The column branch after MTF

21 December 2026. Follow-up diagnostic while PR #3860 is in review.
The initial grid showed no column headroom between the ordinary reverse
LF walk in passes and Plain's forward scalar walk. The integrated column
path itself is unchanged, but its training totals differed across builds.
Do other *existing* inverse walks taking the same L and counts leave a
way to recover a column miss if the physical experiment sees one?

This does not alter the registered experiment, the column rule in
`RULE.md`, the release or any factorial file. The parent remains
`d22f44bb18ea848585a7be6b99039d8076167fc2`. Work only on the two column
files, records and random, with the original scanner, compact front and
`decode_owned` boundary through CRC, one pinned core, both layouts and
the original SHA checks and byte comparison. No conversion from a record
front is assumed. Keep the M-only and RBSM controls, and Plain.
Measure these five additional alternatives in scratch copies.

* Build forward T and use the bitmap segmented walk (`walk_fast` on
  blocks above the cutoff). Also price the flagged walk and the room
  walk of that table. Each starts at Ψ(p) and emits in forward order.
* Build LF and use the plain backward walk. Also price the existing
  32-lane, 512-segment room walk on LF with prefetch disabled. Both
  preserve the direction convention and use the checked parent build.
  The standard LF room walk uses L1 prefetch.

The single-worker screen does not grant a second worker for free.
A cooperative column build needs checkpoints. The K=1 cooperative
record walk has no inter-worker parallelism to exploit. Moving the
same implementation to another scratch buffer does not earn a separate
oracle choice. Assembly mode, input and placement are held fixed.

## Pre-data test

Use the remaining eight sweeps on these originals, with the same seeded
shuffle/reverse pairing. This brings each fixed column control to at most
32 timed sweeps (12 initial + 12 integrated + 8 here). Even counting
the integrated binaries as three separate arms, the original 28, four
growth variants, three integrated and these five total 40 per layout.
The 12 local CPU-hour cap still applies. Verify code generation and
record the complete grid, including failures.

Sum per-block medians after charging the original counted branch on
every decision. Report the optimistic and even/odd cross-sweep oracle
vs RBS, suppressing the M-only binary as a second copy of its LF walk.
Keep each original together. The first two blocks per file are training,
the third held. These are diagnostic replications of known inputs. The
held column blocks were already seen in the earlier integrated test.
Nominate a single alternate for columns above 65,536 rows only if it
saves at least 2% vs RBS over training blocks in each build, wins at
least six of eight training sweeps in each, and loses at most 1.5% on
each training file in each. Prefer the smallest worst-build ratio, with
a deterministic name tie break. Price that nomination on held blocks
and in leave-one-file-out stress tests. A nomination cannot enter
the frozen run. Any follow-up needs its own registration and evidence.
No ten-thread or no-headroom inference from this comparison alone.

## Results

All 18 compiled executables passed the byte comparison and disassembly
checks. Each layout gave 384 downstream observations over six originals.
The counted decision charge on four training originals totalled 11.83 ns
and 9.88 ns. The table gives training cost ratios vs the ordinary RBSM
binary on these blocks and wins out of eight paired sweeps.

| Column consumer | Default | Wins | jcc32 | Wins |
|---|---:|---:|---:|---:|
| Fixed M (same walk) | 1.040 | 3 | 1.014 | 4 |
| Forward plain | 8.526 | 0 | 8.269 | 0 |
| Forward bitmap | 2.309 | 0 | 2.320 | 0 |
| Forward flagged | 1.840 | 1 | 1.907 | 0 |
| Forward room | 1.583 | 1 | 1.516 | 0 |
| Reverse plain | 7.955 | 0 | 7.572 | 0 |
| Reverse room, prefetch off | 1.051 | 5 | 1.045 | 3 |

No alternate qualified, including when either file was omitted. Retain
the ordinary LF walk with L1 prefetch. The per-block minimum, net of the
decision charge, saved 0.82% / approximately zero on training rows, and
1.12% / approximately zero on all six. Selecting and pricing on separate
halves gave −5.02% / +2.19% on training and −4.86% / +1.81% on all six.
The latter uses half-sample medians for both choice and comparison. It
is noisy enough here to exceed the pooled-median estimate in one layout.
For example, the two copies of the standard walk themselves ranged from
0.87 to 1.55 on the short held random block. No claim of parallel speed
or cause follows from these differences.

Read the full [ratios and counts](column-grid/report.json) with
`python3 -B "$P/column_score.py" "$P/column-grid"`. A new independent
replication can run `python3 -B "$P/columns.py" build "$work"`, then
`python3 -B "$P/columns.py" measure "$work" --result "$work/grid"`.
Supply `--reuse "$first"` to the build to reuse the four original binaries
per layout in a screen worktree whose hashes match the committed grid.
The checkpoint for this diagnostic is `abdc8a9ce`, with code at
`1d4fd9801`. No change to the registration or the worker.
