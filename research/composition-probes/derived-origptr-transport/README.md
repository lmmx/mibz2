# Derived-column primary-index transport against libbzip2

Investigation `decoder-composition--derived-origptr-transport` (derived-BWT campaign lead 8).
Registration: [registration.md](registration.md), frozen before code and data.

**Verdict: PASS (E1–E5).** Theorem 4 of
[extended derived BWTs and the primary index](../../../docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md)
holds as a production property: for any column, any `origPtr` and any context, the derived
column with the transported `(π_W, δ_W)` (and the disjoint-cycle fallback) rebuilds exactly what
libbzip2 1.0.8 outputs, and rejects exactly when libbzip2 rejects.

| suite | blocks | accepted | rejected | invalid columns | partial laps | Inside | OutsideMeeting | OutsideDisjoint | Absent |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| S1 `{0,1}` ≤ 10, every origPtr, every context ≤ 2 | 20,480 | 16,754 | 3,726 | 18,003 | 9,808 | 36,868 | 47,858 | 20,976 | 4,902 |
| S1 `{0,1,2}` ≤ 6 | 7,107 | 5,853 | 1,254 | 5,703 | 2,070 | 12,030 | 17,106 | 12,996 | 30,048 |
| S2 random to 4,096 B, half malformed | 4,000 | 3,857 | 143 | 1,997 | 1,971 | 1,718 | 10,395 | 305 | 3,558 |
| S3 libbzip2 encoder (periodic, random, text) | 1,282 | 1,282 | 0 | 0 | 0 | 3,345 | 8,193 | 0 | 0 |
| S4 held-out Wikidata, 10 contexts each | 116 | 116 | 0 | 0 | 0 | 130 | 914 | 0 | 116 |

Negative control: 997 transports shifted by one row or one byte, each written into a stream with
its own CRC; libbzip2 rejected all 997, so E1 is not blind to an off-by-one transport.

## How the oracle is used

Each `(column, origPtr)` is written as a one-block stream by the repository's own block writer
(`tests/common::craft`, included read-only by `#[path]`) with the block and stream CRCs computed
from the **derived path's** output. libbzip2 must then return exactly that output, or reject the
stream exactly when the derived path rejects (`origPtr ≥ n`, a block ending inside an RLE1 run).
The repository's sequential decoder is run on the same stream and must agree with libbzip2.

## Using it as the gate for a derived path in `src/`

`tests/transport.rs::check_block` calls the reference `rebuild` in [src/lib.rs](src/lib.rs).
Point it at the fast path instead (its output for a column, `origPtr` and context) and run
`cargo test --release` here; set `MIBZ2_WIKIDATA` to the corpus rebuilt by
`bench/wikidata.py build` (SHA-256 `82f65ace…c29915`) for S4.

## Limits

- Rejection cases are compared on acceptance only; a stream whose output libbzip2 computes but
  whose CRC then fails would also read as a rejection. The rejected classes here are the two
  libbzip2 refuses outright.
- The reference path is for exactness, not speed; it says nothing about acquisition cost.
- A stream of several blocks is several BWTs; nothing here merges blocks.
