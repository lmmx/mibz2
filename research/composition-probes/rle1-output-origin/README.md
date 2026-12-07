# Does choosing the output origin after RLE1 pay in the copy-free crossing cell?

Investigation `decoder-composition--rle1-output-origin` (lead 6b of `decoder-composition`).
Registered 7 December 2026, **before any timing**. Diagnostic oracle screen on a research
branch: no production path, adoption or release gate changes.

## Question

The note [choosing-the-output-origin-after-rle1.md](../../../docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md)
proves that a worker can spell a block at a fixed offset P = 256, learn RLE1's peak prefix
growth H in the run pass it already makes, and return the slice starting at P - H. The sources
and destinations are then exactly those of a writer that knew H in advance, and the bytes that
move are the literals before the first run instead of everything after it. On Wikidata x4 that
removes **186,789,824 B** of the 945,571,848 B of logical movement inside the workers (identical
on the 932 Open occurrences alone). The wall time and the change in memory-controller bytes are
unmeasured. This run measures them in the cell where real MTF/RLE2 barely crossed 83.88 ms.

## Prior attempts

- `decoder-composition--rle1-inplace-shift` (2 December, STOP; frontier/dead-ends.tsv): four
  exact schedules for the same finish, all with the spelling at byte zero, none beat the
  shipped in-place RLE1 (late up-shift 0.994x, a tie). It also found all RLE1 byte moves to be
  about 0.54% of a one-thread decode on the VM. What changes here is the premise: the spelling
  never begins at byte zero, so the suffix shift is not reordered but avoided, and the start
  travels with the block to the reader instead of being normalised.
- The note's proof, census, checkers and decision rule (sections "Choose the slice after
  spelling" and "The physical distinction"), which this registration adopts unchanged.
- The cell: `oracle-crossing-mreal` (`../oracle-crossing-composition/mreal/`, bundle
  `oracle-crossing-mreal/run-20261207T013247Z.tar.gz`): `SCa0` at 82.75 ms, 10 of 12 rounds at
  or below 83.88 ms, 1.298 GB per decode.

## Arms

All three are that cell's `SCa0`: scanning and construction ideal, segment codes and order
supplied to the vendored slab walk, the unread edge scratch copy skipped, MTF/RLE2 real, RLE1
real, the ordinary 256 KiB `Read` delivery (every decoded byte copied to the caller). Only the
finish of the four-lane (Open) blocks walked with supplied codes differs; every other block
takes its control path.

| arm | four-lane blocks spelled at | RLE1 output start |
|---|---|---|
| `A` | byte zero | 0: the existing in-place finish, which shifts the suffix from the first run up by H (**control**) |
| `B` | +256 (`ideal::origin::PAD`) | `256 - g`, with `g` the block's H recorded in the untimed record pass and supplied as a u16 hint (3,448 B for x4) |
| `C` | +256 | `256 - H`, H taken by the real finish from its own run list (**primary**) |

B and C share one finish (`rle::unrle_late_origin`): it finds the runs exactly as the existing
finish does, then compacts forward from `pad - g`. B's hint is never trusted: every run's fill
is checked before it is stored, and a fill that would reach unread input (only a short hint can
cause one) decodes the intact rest out of place (counted as a guard trip). Where the gap exceeds
256 the intact spelling is moved down to byte zero and the existing finish runs (counted as a
fallback, and charged: a full copy). The start travels with the buffer through the ready
queue (`parallel.rs`): the reader's cursor begins at it, the ready-byte cap counts only decoded
bytes, and `read_block` would copy the rest out (counted; none expected under `Read`). The
reserve is zeroed on every block (charged). No public API changes; all of this is behind
`ideal-crossing`.

## Implementation

Branch `research/rle1-output-origin`, from `research/oracle-crossing-mreal` at `b113c9cc`.

- `src/ideal/origin.rs`: the origin switch, the record pass's gaps, the thread-local hand-off
  of the spelling's reserve and the block's start, and counters.
- `src/open/lanes/crossing.rs`: `walk_at`, the slab walks with a base offset through every
  index operation (the flush bound, the chunk permutation, the truncate/resize to the cycle,
  the tail placement and `repeat_at`). The direct walks and the fallback ignore it.
- `src/rle.rs`: `unrle_late_origin`, and `peak_growth` for the record pass.
- `src/lib.rs` (`decode_owned`, run-records route): a padded block takes the late finish; the
  record pass records every block's H.
- `src/parallel.rs`: the start, by place, beside the ready block; the reader's cursor.
- `src/main.rs`, `physical.py`, `physical.sh`: the mreal child and scorer with these arms.

Exactness: `rle::tests` compare `unrle_late_origin` with `unrle` on every existing RLE1 case
(edge runs, every seam offset, low alphabets, tile boundaries) at reserves 0, 3 and 256, with H
computed and with hints of 0, H - 1, H, H + 1 and H + 300, by every kernel: same bytes and CRC
from the returned start (at `pad - H` when computed and fitting), or the same error. The crossing
tests check every arm at bases 0, 3 and 256 into fresh, shorter and longer poisoned buffers.

## Checks at the registering head (VM; not evidence of time)

4-vCPU cloud VM, Rust 1.99.1, network available. `cargo test --release --lib` with
`scan-oracle,ideal-crossing,ideal-mtf,ideal-rle1,ideal-delivery`: 233 passed. Clippy with those
features and `--all-targets`: clean. The smoke grid (three rounds, smoke corpus): valid, every arm
libbzip2-identical, two four-lane blocks (both H = 0). One child per arm on Wikidata x4 at 10
requested threads (lazy plan), each hash-checked against libbzip2 in its record, timed and check
passes:

| arm | four-lane blocks late | H = 0 | fallbacks | guard trips | starts supplied | literal bytes moved before the first run | literal bytes moved in all |
|---|---:|---:|---:|---:|---:|---:|---:|
| A | 0 | | | | | | |
| B | 932 | 696 | 0 | 0 | 932 | 12,800,412 | 758,778,124 |
| C | 932 | 696 | 0 | 0 | 0 | 12,800,412 | 758,778,124 |

The 236 Open occurrences with positive peak are the note's 236. The native late finish moves
758,778,124 B in the 932 Open occurrences; the note's census gives 758,782,024 B over all 1,724
occurrences, so the other 792 contribute 3,900 B, as the note's equal Open-only difference
implies. The record pass stored 1,532 starts (3,064 B as u16; every block on the run-records
route). Each arm's caller copy is 838,800,784 B.

## Frozen contract

As the mreal run's: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`,
clean checkout at the ready pin; Wikidata x4 (838,800,784 B out) against libbzip2; each child
one fresh process, `BzReader::parallel(data, 10)` unpinned (8 lazy workers), record pass, timed
decode into a sink through 256 KiB `Read` calls, hashed check pass; memory-controller reads and
writes around the timed decode with per-child, per-event idle correction; the timed decode's
peak resident set (VmHWM after resetting it). 12 complete paired rounds, arm order from
`random.Random(20261210 + round)`, per-child timeout 180 s. One attempt; measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`; the note's, fixed before timing)

**VOID** as the mreal run (incomplete or duplicated grid, failed child, output differing from
libbzip2, plan differing, supplied information missing, a replay falling back, construction not
ideal, any arm copying scratch bytes, a median package temperature more than 5 °C from `A`'s, or
one unreadable outside smoke), and also: the four-lane block count differing between children;
any arm's caller copy differing from the output length; `A` placing any block late; `B` or `C`
not finishing every supplied four-lane block late; any late block normalised for `read_block`;
`B` missing a recorded start or tripping the guard; `C` using a recorded start. Missing or
multiplexed memory-controller readings leave bytes unmeasured, not void.

**Changed cell**: `A`'s median outside the restoration run's 79.186–91.998 ms round range, or
fewer than 8 of `A`'s rounds at or below 83.88 ms. The class is still computed and labelled
`CHANGED CELL`.

A challenger (`B` or `C`) is **credited** with headroom if its median is at most 83.88 ms, at
least 8 of 12 rounds are at most 83.88 ms, and the upper bound of its paired 95% wall-ratio
interval against `A` is below 1.

- **LATE-ORIGIN-PAYS** if `C` is credited: restoring upstream work can use the measured paid
  slice directly;
- **SUPPLIED-START-ONLY** if only `B` is: test the origin hand-off and its placement under load
  before pricing anything that supplies it;
- **NO-PLACEMENT-HEADROOM** otherwise: keep the algebra and counts and stop this placement route
  in this cell.

Reported beside the class: each challenger's paired wall ratio and read, write and total byte
differences against `A`; fallbacks, guard trips, H = 0 blocks, literal bytes moved before the
first run and in all, offset deliveries, recorded-start bytes and the timed peak resident set.
Without a crossing paid by `C` the allowable constructor cost stays unpriced, and the pinned
10T/8W target would still need its own composed measurement.

## Running it

Workstation: `just submit bench-rle1-output-origin` at the ready pin. Local smoke:
`python3 research/composition-probes/rle1-output-origin/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/rle1-output-origin/test_physical.py` and
`cargo test --release --lib --features scan-oracle,ideal-crossing,ideal-mtf,ideal-rle1,ideal-delivery`.

## Result (i9, 7 December; frozen scorer reproduces the bundle's outcome)

**VALID: NO-PLACEMENT-HEADROOM**, in an unchanged cell. `A` 82.42 ms (10 of 12 rounds at or below
83.88 ms), `B` 82.39 ms (8 of 12), `C` 82.78 ms (10 of 12). Paired wall ratios against `A`:
`B` 1.0126 [0.9783, 1.0481], `C` 1.0045 [0.9842, 1.0252]. Memory-controller bytes per decode
against `A`: `C` −0.0005 GB [−0.047, 0.046] (reads +0.001, writes −0.0015), `B` +0.026 GB
[−0.031, 0.083]. The timed peak resident set is unchanged at about 604 MB. Every arm ran as
registered: 932 late blocks in `B` and `C` (696 with H = 0), no fallback, guard trip or
normalisation, and `B` was given every start. Rows: [findings.tsv](findings.tsv); bundle
`rle1-output-origin/run-20261207T033733Z.tar.gz` (SHA-256 c19b06e7…) at evidence e8a8e485.

Per the frozen rule: keep the algebra and counts and stop this placement route in this cell. The
186,789,824 B of logical movement it removes (0.19 GB of source bytes per decode) is memmove inside L2-hot
worker buffers, which at eight workers is below what wall time or the memory controller resolves.
This agrees with `rle1-inplace-shift`'s finding that all RLE1 byte moves are a fraction of a
percent of a decode. The constructor cost that a supplied start would be allowed stays unpriced,
because nothing here pays for one. The caller copy (838.8 MB under `Read`) is the larger
delivery cost, and `bench-oracle-crossing-lend` measured lending it at 0.9702 for real MTF/RLE2.
