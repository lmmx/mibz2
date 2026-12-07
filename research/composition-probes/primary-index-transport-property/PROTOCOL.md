# primary-index-transport-property: frozen protocol

Investigation `decoder-composition--primary-index-transport-property` (programme
`decoder-composition`), derived-BWT campaign lead 8
([campaign](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md)).
Draws on Theorem 4 of
[extended derived BWTs and the primary index](../../../docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md)
at `617ee6b2df`. Frozen on 6 December 2026 before any code was run. Any change to the contract,
suites or rule below is a new registration, appended, never an edit.

## Question

Does a decode that sees **only** a derived column at a context `w` (word codes in row order),
its word dictionary, the transported primary `(π_W, δ_W)`, the block length `n`, the block CRC
and, when `origPtr`'s cycle misses `W`, one self-return exception word, reproduce libbzip2 1.0.8's
result exactly (the same bytes, or an error exactly when libbzip2 errors) for every column, every
`origPtr` and every occurring context, malformed columns included, and for the real encoder's
choice of copy in periodic blocks?

This is a correctness property and its harness, not a performance claim. It is meant to become
the gate any derived path must pass before entering `src/`.

## Exact contract

- **Oracle:** libbzip2 1.0.8 (the `bzip2` crate, static, the root crate's dev-dependency
  version) decoding the whole stream. A stream is written with the root test suite's block
  writer (`tests/common/mod.rs` `craft`, copied, not edited), so arbitrary columns and
  `origPtr`s are expressible.
- **Derived decoder (unit under test):** a trait `DerivedWalk` with a reference implementation.
  It is given `DerivedBlock { codes, dict, pi, delta, exception, n }` and nothing else from the
  column. It builds the derived stable LF from `codes` alone, walks forward from `pi`, spells
  dictionary words, drops `delta` bytes and returns `n` walk bytes (laps repeat). When
  `exception` is present it returns that word repeated to `n` bytes. Inverse RLE1 and the CRC
  are applied afterwards by an independent plain routine, so the unit's output is compared at
  the same point as libbzip2's.
- **Producer (test side, not under test):** from the column `L` alone, the stable LF, the
  interval of `w` by backward search, each `W`-row's incoming return word by walking LF to the
  previous `W`-row, the dictionary ordered by complete return word `r·w`, and the transport by
  walking LF back from `origPtr`. The producer also asserts Theorem 1 directly (derived stable LF
  equals first return of LF), so a failure names the theorem or the transport.
- **Error contract:** `origPtr ≥ n`, a block ending inside an RLE1 run and a CRC mismatch must
  each make both sides fail; the derived side may not report success where libbzip2 errors, or
  the reverse. Error kinds are not compared (libbzip2 reports one data-error code).
- The shipped decoder (`mibz2::decode`) is run on every crafted stream as a cross-check; a
  disagreement with libbzip2 is reported separately and is not this investigation's verdict.

## Suites

1. **Exhaustive columns.** Every string over `{a, b}` of length 1..=10 and over `{a, b, c}` of
   length 1..=7 as a column; every `origPtr` in `0..n`; every context of length 1..=3 that
   occurs (nonempty backward-search interval). Every one-cycle, multi-cycle (malformed) and
   non-primitive column is included, as are columns whose walk stops partway through a lap.
2. **Malformed headers.** For each column of suite 1 with `n ≤ 6`: `origPtr = n` and `n + 7`,
   and the correct-CRC stream with the CRC bit-flipped.
3. **Random wide columns.** 400 seeded columns of length 2..=4096 over alphabets of 2..=256
   bytes (skewed and uniform), five random `origPtr` each, contexts: all occurring of length 1,
   ten random occurring of length 2..=8, and the full row of `origPtr` truncated to lengths 1..=6.
4. **Periodic blocks and the real encoder.** Every block over `{a, b}` of length 1..=14 with no
   run of four (RLE1 the identity), compressed by libbzip2 at level 9; `origPtr` parsed from the
   stream; the column built by sorting rotations. Assert the column equals the sorted-rotation
   column, row `origPtr` equals rotation 0, and the derived decode at every occurring context of
   length 1..=3 reproduces the input. Count the copy chosen in periodic blocks. Plus 12 seeded
   text blocks of 1..=64 KiB (RLE1 applied by the test before sorting) through the same check at
   contexts of length 1..=4 drawn from the block.
5. **Multi-block streams.** 50 seeded streams of 2..=5 blocks from suites 1 and 3 with per-block
   contexts, compared as whole streams.

## Decision rule

- **PASS:** zero mismatches and zero side-disagreement on errors across all five suites, with
  the case counts (`Inside`, `OutsideMeeting`, `OutsideDisjoint`, partial-lap, error class)
  reported. The harness is then the gate named for any derived path entering `src/`.
- **SCOPED FAILURE:** any mismatch is recorded with its minimal witness and classified as a
  failure of Theorem 1, of the transport (Theorem 4), or of the error contract. No patching
  around it; the theorem's statement is corrected before anything else.

## Budget

Three active work hours on this container's CPU. No workstation queue, spending, timing claim
or root/production edit; the root `tests/` promotion is the named next action, under ordinary
acquisition when a derived path is proposed for `src/`.
