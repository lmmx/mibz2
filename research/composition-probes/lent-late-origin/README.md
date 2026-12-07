# Does the late output origin pay once nothing re-copies the output?

Investigation `decoder-composition--lent-late-origin` (lead 9 of `decoder-composition`,
owner-requested 7 December 2026). Registered **before any timing**. Diagnostic oracle screen on
a research branch: no production path, adoption or release gate changes, and no public API
decision (lending is `BzReader`'s existing `BufRead::fill_buf`; the start-preserving block hand-off
added here is `#[doc(hidden)]` and exists only under the research feature `ideal-crossing`).

## Question

Two results meet in one cell:

- **Lending** (lead 1's follow-up, `../oracle-crossing-composition/lend/`, pin `cf8801d3`, bundle
  `oracle-crossing-lend/run-20261207T024202Z.tar.gz`): with scanning and construction ideal,
  codes and order supplied, the scratch copy skipped and MTF/RLE2 real, consuming each decoded
  block through `fill_buf` instead of copying it out through `Read` put the cell at **80.81 ms**
  (`SCa0L`, 11 of 12 rounds at or below 83.88 ms, margin 3.07 ms, 1.261 GB per decode).
- **The late origin** (lead 6b, `../rle1-output-origin/`, pin `46dc6fdd`): spelling each
  supplied four-lane (Open) block at +256 and returning the slice from `256 - H`, with H the
  block's peak RLE1 prefix growth found by the real finish, removes 186,789,824 B of the
  945,571,848 B of logical movement inside the workers on Wikidata x4. Its registered arms
  charge the ordinary `Read` copy, and through `Read` at least 594 MB still go to later calls
  (the note's bound), so a saving inside the worker may be hidden behind the caller copy there.

With lending there is no caller copy. The composed question: **does the late origin's saving
reach the wall, and the memory controller, when nothing downstream re-copies the output?**

This is distinct from lead 6b's own run (same cell, but every arm pays the caller copy) and from
the lend run (same delivery, but every Open block finished at byte zero). If 6b's own result is
that its arm C does not beat A through `Read`, this cell still asks a distinct question: whether a
saving hidden by the copy appears without it. The registration is frozen either way; 6b's result
is read before this one is timed, and reported beside it, not used to change this rule.

## Prior attempts

- `decoder-composition--rle1-inplace-shift` (2 December, STOP; frontier/dead-ends.tsv): four exact
  schedules for the RLE1 finish with the spelling at byte zero; none beat the shipped in-place
  finish (late up-shift 0.994x, a tie), and all RLE1 byte moves were about 0.54% of a one-thread
  VM decode. Lead 6b changed the premise (the spelling never begins at byte zero); this run changes
  the delivery (nothing re-copies the output afterwards).
- Lead 6b (`decoder-composition--rle1-output-origin`), whose finish, offset walk, ready-queue start
  and record pass this run reuses unchanged.
- The lend run, whose consumer this run reuses unchanged.

## Arms

Both arms are the lend run's `SCa0L`: scanning and construction ideal, segment codes and order
supplied to the vendored slab walk, the unread edge scratch copy skipped, MTF/RLE2 real, RLE1
real; the timed decode is `BzReader::parallel(data, 10)` consumed through `fill_buf`/`consume`,
folding every lent byte (a wrapping sum of 8-byte words and the tail). Only the finish of the
supplied four-lane blocks differs.

| arm | four-lane blocks spelled at | RLE1 output start | delivery |
|---|---|---|---|
| `AL` | byte zero | 0: the existing in-place finish (**control**; lend's `SCa0L`) | lent |
| `CL` | +256 (`ideal::origin::PAD`) | `256 - H`, H from the real finish's own run list (6b's arm C) | lent **from that start** |

## Implementation

Branch `research/lent-late-origin`, from `research/rle1-output-origin` at `46dc6fdd` (6b's
registered pin).

- `src/parallel.rs`: the reader remembers where its current block's output begins
  (`Reader::start`). `StreamDecoder::read_block_at` (hidden, `ideal-crossing` only) lends a block
  no `read` has touched whole, with that start, instead of normalising it; a block a `read` took
  part of comes back as its rest, at 0, as before. `read_block` under `ideal-crossing` is
  `read_block_at` followed by the old normalising copy where the start is nonzero (counted as
  `normalized`, as in 6b); without the feature it is unchanged.
- `src/read.rs`: under `ideal-crossing`, `BzReader::fill_buf` takes `read_block_at` and starts
  its cursor at the block's start, so the lent slice is `block[start..]` with no copy.
- `src/ideal/origin.rs`: one more counter, `offset_lent` (blocks lent with a nonzero start).
- `src/main.rs`: 6b's child with the lend run's timed consumer and these two arms; after every
  existing check, a lending arm runs one more untimed decode through `fill_buf` that pipes the lent
  slices to sha256sum and must equal libbzip2's digest (so the late starts of the lent slices are
  checked, not only their byte count), along the same origin path.
- `physical.py`, `physical.sh`, `test_physical.py`: 6b's scorer and recipe with these arms, the
  lending checks and the rule below.

## Checks at the registering head (VM; not evidence of time)

4-vCPU cloud VM, Rust 1.99.1. The smoke grid (three rounds, smoke corpus): valid, both arms
libbzip2-identical, every block lent and none normalised. One child per arm on Wikidata x4
(10 requested threads), each with its record, check and hashed lent passes equal to libbzip2:

| arm | supplied four-lane blocks | finished late | H = 0 | delivered at an offset | lent at an offset | normalised | caller copy |
|---|---:|---:|---:|---:|---:|---:|---:|
| AL | 932 | 0 | | 0 | 0 | 0 | 0 B |
| CL | 932 | 932 | 696 | 932 | 932 | 0 | 0 B |

CL's late finish moves 12,800,412 B before the first run and 758,778,124 B in all, as in 6b's
registration. Library tests and clippy: see the investigation record.

## Frozen contract

As the lend and 6b runs': i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked
--release`, clean checkout at the ready pin; Wikidata x4 (838,800,784 B out) against libbzip2;
each child one fresh process, `BzReader::parallel(data, 10)` unpinned (8 lazy workers), record
pass, timed lent decode, hashed check pass, hashed lent pass; memory-controller reads and writes
around the timed decode with per-child, per-event idle correction; the timed decode's peak
resident set. 12 complete paired rounds, arm order from `random.Random(20261210 + round)`,
per-child timeout 180 s. One attempt; measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as 6b's run (incomplete or duplicated grid, failed child, output differing from
libbzip2, plan differing, supplied information missing, a replay falling back, construction not
ideal, any arm copying scratch bytes, a median package temperature more than 5 °C from `AL`'s,
or one unreadable outside smoke, four-lane block counts differing, `AL` placing or lending any
block late, `CL` not finishing every supplied four-lane block late, `CL` using a recorded start),
and also: any arm not lending, or copying any byte to the caller; any block normalised; in `CL`,
an offset block delivered to the reader but not lent from its start. Missing or multiplexed
memory-controller readings leave bytes unmeasured, not void.

**Changed cell**: `AL`'s median outside the lend run's `SCa0L` round range (77.61 to 89.08 ms), or
fewer than 8 of `AL`'s rounds at or below 83.88 ms. The class is still computed and labelled
`CHANGED CELL`.

Class, from `CL`'s paired 95% wall-ratio interval against `AL`:

- **LENT-ORIGIN-HELPS** if it lies wholly below 1: the late origin's saving reaches the wall once
  nothing re-copies the output;
- **LENT-ORIGIN-HURTS** if wholly above 1;
- **LENT-ORIGIN-UNRESOLVED** otherwise.

Reported beside the class: the median milliseconds saved; the paired difference in
memory-controller bytes (reads, writes, total) with its interval; for each arm whether it
**crosses** (median at most 83.88 ms and at least 8 of 12 rounds at most 83.88 ms) and its margin;
the lowest crossing arm, which is the lead's "lowest composed cell"; the origin counts and the
timed peak resident set.

## Prediction (frozen with the rule)

The 186.8 MB of logical movement removed is spread over 8 workers; at memmove rates it is a
couple of milliseconds of summed worker time per worker at most, partly offset by zeroing the
reserve and by offset indexing in the walk. Prediction: `CL` minus `AL` between -2.5 and +0.5 ms
in median, most likely about -1 ms; class most likely UNRESOLVED or HELPS by a small margin;
memory-controller bytes lower by less than 0.19 GB. Both arms cross.

## Running it

Workstation: `just submit bench-lent-late-origin` at the ready pin. Local smoke:
`python3 research/composition-probes/lent-late-origin/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/lent-late-origin/test_physical.py` and
`cargo test --release --lib --features scan-oracle,ideal-crossing,ideal-mtf,ideal-rle1,ideal-delivery`.

## Result (i9, 7 December 2026; appended after the run, rule unchanged)

Bundle `lent-late-origin/run-20261207T042348Z.tar.gz` on the `evidence` branch at `8f445adc`
(sha256 `92171c1c…52a3`), pin `0059d192`; the frozen scorer reproduces its `outcome.txt`.

**VALID: LENT-ORIGIN-UNRESOLVED.** Cell unchanged (`AL` 80.82 ms, 12 of 12 rounds at or below
83.88 ms, inside the lend run's 77.61–89.08 ms range).

| arm | median wall | rounds ≤ 83.88 ms | margin | wall ratio vs AL [95%] | DRAM per decode | summed walk | peak RSS |
|---|---:|---:|---:|---|---:|---:|---:|
| AL | 80.82 ms | 12/12 | 3.06 ms | 1 | 1.244 GB | 347.7 ms | 604,802 kB |
| CL | 80.64 ms | 11/12 | 3.24 ms | 1.0020 [0.9849, 1.0195] | 1.246 GB | 347.3 ms | 603,932 kB |

Paired memory-controller difference CL − AL: −14.6 MB [−53.9, +24.6] (reads −9.8 MB
[−38.0, +18.4], writes −4.8 MB [−16.3, +6.7]); median wall saved 0.18 ms, inside noise. Every
round valid: all 932 supplied Open blocks finished late and were lent from `256 - H`, none
normalised, no caller copy, every lent pass libbzip2-identical.

Reading. Removing the caller copy did not uncover the late origin's saving: lead 6b found none
through `Read` (C/A 1.0045 [0.9842, 1.0252]), and lent delivery finds none either. The 186.8 MB
of logical movement it removes is the suffix shift of a block the worker has just spelled, so it
moves cache-resident bytes and shows neither in DRAM bytes nor at the wall at 8 workers; the copy
was not what hid it. The prediction (−2.5 to +0.5 ms, most likely about −1 ms; DRAM lower by less
than 0.19 GB) bracketed the result but overestimated the saving. The lowest composed cell with
MTF/RLE2 real therefore stays lent delivery with the existing finish, about 80.6–80.8 ms (margin
about 3.1 ms), and the late origin is not a lever in it. Lead 6a's per-pass result
(the research build's per-byte MTF record count, about 2.5 ms in the lending cell) applies to
both arms alike, so it does not touch this paired comparison.
