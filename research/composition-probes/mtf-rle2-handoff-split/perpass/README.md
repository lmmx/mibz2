# Follow-up: the research-only per-byte count, and labels against record writes

Part of investigation `decoder-composition--mtf-rle2-handoff-split` (lead 6a). Registered 7 December
2026 after the split's result and **before any timing of these arms**. Diagnostic oracle screen:
no production path, adoption or release gate changes.

## Why

The split (`../`, bundle `mtf-rle2-handoff-split/run-20261207T025043Z.tar.gz`, pin `c82a03f2`,
`../findings.tsv`) was VALID: SHAPE-UNRESOLVED. Supplying the run shape saved 1.88 ms of the paired
18.44 ms `SCa0 - SCMa0` (widths 0.52 ms and the token read 1.36 ms, neither resolved; the token
read's DRAM saving, 0.176 GB [0.110, 0.241], bought no resolved wall). **90% (16.56 ms
[13.58, 19.54]) sits in `labels_and_records`**: the list updates and the record writes that the
supplied records skip.

Reading that step's code shows a confound common to both runs and to the real-MTF run's 19.72 ms.
Every `ideal-mtf` build makes `front_avx2` (and the shape consumer, which copies it) count each
byte's records after writing them (`Runs::per`, a pass over every record with a dependent
increment per record). Production never makes that pass (`per` exists only under `test` or
`ideal-mtf`), and in a timed pass with MTF/RLE2 real nothing reads it: only `Record` does (the M
store and the shape check). `SCMa0` does not make it (its replay hands `per` over). So part of
what every arm after `SCa0` has called "real MTF/RLE2" is research overhead, and the remainder
still mixes two different costs: the list updates (labels) and the record writes.

## Arms

The split's setting throughout (scanning and construction ideal, codes and order supplied, the
unread edge scratch copy skipped, the shipped 10T/8W plan). New run-time switches, both exact:
`mtf::set_per_pass(false)` skips the per-byte count in the timed and check passes (Record keeps it);
`shape::set_labelled(true)` hands the consumer the **labelled shape**, each entry's rank replaced
outside the clock by the byte the block's move-to-front list gives it, so the consumer makes no
list update and only writes the records (`shape_avx2::<true>`, the same kernel without the
`(f0, f1)` shuffles).

| arm | MTF/RLE2 input | per-byte count |
|---|---|---|
| `SC` | symbols; shipped walk, copying (control) | yes |
| `SCa0` | symbols: real `runs::front` (the split's and mreal's arm, replicated) | yes |
| `SCa0n` | symbols: real `runs::front` | **no** (production-faithful) |
| `SCa0sn` | supplied shape (rank, width): list updates and record writes real | no |
| `SCa0ln` | supplied labelled shape (byte, width): record writes real | no |
| `SCMa0` | supplied records (factor M) | none made |

Steps (each a paired difference; they telescope to `SCa0 - SCMa0`): `per_pass` (`SCa0` to `SCa0n`),
`shape` (`SCa0n` to `SCa0sn`), `labels` (`SCa0sn` to `SCa0ln`), `records` (`SCa0ln` to `SCMa0`).
`SCa0n - SCMa0` is the production-faithful price of real MTF/RLE2 in this setting.

What each input carries: the shape and the labelled shape are the same size as each other (one
`u16` per literal, the same escapes) and about the size of the records (Wikidata x4 distinct blocks:
30.8 MB of shapes against 33.5 MB of records); `SCa0ln` reads its entries and writes records,
`SCMa0` writes none. So `records` prices writing the records from a stream of the same size, not a
reduction in what crosses.

## Exactness

The record check now checks both forms against the real front on every recorded block, both
kernels (records, counts, per-byte records, rows); the unit test
`runs::tests::miri_shape_consumer_equals_front` covers the labelled form too (12,000 synthetic
blocks; release, and Miri with the scalar and the AVX2 kernel). Skipping the per-byte count is
exact because nothing reads `per` outside `Record`; the decode's output is still checked against
libbzip2 in every child.

## Frozen contract

As the split's, with these six arms, seed 20261211, 12 complete paired rounds, per-child timeout
180 s, one attempt, measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the split's, and also if any child's per-byte-count flag differs from its arm's.

**Primary** (`SCa0n` against `SCa0`): **PER-PASS-INFLATES** if the paired ratio's 95% interval lies
below 1; **PER-PASS-ANOMALY** if above; **PER-PASS-UNRESOLVED** otherwise. Reported: its paired
saving and share of `SCa0 - SCMa0`, and `SCa0n - SCMa0`.

**Secondary** (labels against records): per round, `labels` minus `records`;
**LABELS-DOMINATE** if its 95% interval lies above 0, **RECORDS-DOMINATE** if below,
**SPLIT-UNRESOLVED** otherwise. Each step's class (SAVES / COSTS / UNRESOLVED), saving, share and
memory-controller bytes are reported, with whether `SCa0n` crosses 83.88 ms by the split's rule.

**What each result points to** (fixed now): if the per-byte count inflates, every earlier real-MTF
price in this setting is restated without it. If labels dominate, the list updates are the
residual: the move-to-front chain is serial within a block, so the next question is a
representation that resolves labels without the per-literal chain (the existing
`mtf-symbolic-*` and `move-*` families are the prior attempts to read first). If records dominate,
the boundary to test is the record stream itself, with a real producer and a real consumer,
buffered against direct (lead 6a's last clause).

## Running it

Workstation: `just submit bench-mtf-rle2-handoff-perpass` at the ready pin. Smoke:
`python3 research/composition-probes/mtf-rle2-handoff-split/perpass/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/mtf-rle2-handoff-split/perpass/test_physical.py`.

Under lead 6a's standing instruction this recipe is ready-tagged as soon as it is registered and
queued, without waiting for CI; the run is void if Test or Miri later fails on its pin.

## Attempt 1: VOID (implementation fault), repaired before attempt 2

Attempt 1 (pin `cd7b366a`, bundle `mtf-rle2-handoff-perpass/run-20261207T030547Z.tar.gz`, sha256
`151286f595f2`) was VOID by the frozen rule: every `SCa0ln` child failed with a block CRC mismatch
(block 338); the other five arms completed. Cause: the shape store shared labelled shapes between
blocks of equal shape, but a labelled shape also depends on the block's bytes in use
(`seq_to_unseq`), so a block could replay another block's labels. The record check had checked
each block's own labelled shape, not the shared one. Repair (`src/ideal/shape.rs`): plain and
labelled shapes are shared apart, a block's entry conflicts if either differs, and the test
`ideal::shape::tests::shared_shape_different_bytes_replays_each_blocks_records` (two blocks of one
shape with different bytes in use; fails on the old store, passes on the repaired one). Plain
shapes are unaffected (their labels are resolved at replay from the replaying block's own bytes),
so the split's result stands. Arms, contract and rule are unchanged; attempt 2 runs at the repaired
pin. Attempt 1's bundle is not scored for any arm.
