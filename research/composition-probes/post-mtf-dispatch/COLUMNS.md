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
