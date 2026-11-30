# Registration: multistream stream heads as split points, on the i9 (30 Nov)

Claim `multistream-head-split` (probe, P3). Frozen before any i9 data (RULES C1a). Recipe
`just bench-stream-split` (`bench/stream-split.sh` → `bench/stream_split.py`); oracle
`examples/stream_split_oracle.rs`. Premises: `docs/notebook/2026-11-29-explore-multistream-head-split.md`
(the VM explore), the claim's two narrowings of 29 November (lifecycle term L; traced attribution).
This is a diagnostic: it decides no production default.

## Question

On a multistream `.bz2`, every stream after the first starts byte-aligned with `BZh[1-9]` and a
block (or end) magic, so a byte search finds every split point without the serial Huffman scan.
Does splitting there and decoding whole-stream pieces on `c` threads beat the shipped
`decode_parallel(c - 1)` (c - 1 workers plus its scanner: the same compute threads) on the
i9-10900K at c = 10? The VM gave 0.631 / 0.972 / 1.107 at c = 2 / 3 / 4; the i9 has the cores the
VM lacked. The derived 0.49-0.79 assumed the shipped wall equals the scan, which the claim's
narrowing withdrew; no numerical prediction is registered.

## Corpora (pinned, SHA-256 checked; a mismatch is VOID)

- **Text.** `tests/common/mod.rs::corpora`'s text corpus at scale 8, rebuilt from the blobs of
  commit `67389e87` (the VM explore's master), 31,287,422 bytes, repeated 4× (125,149,688 bytes).
  `ab gen` cannot be used: its text is the checkout's own sources, so it changes every commit.
  Each piece compressed by Python's `bz2.compress(piece, 9)` (libbzip2) and concatenated:
  - `textx4-ms400k`: 400,000-byte pieces, 313 streams, 20,674,662 bytes, `9e62a6d4db8ab04a…f5a7`;
  - `textx4-ms900k`: 900,000-byte pieces, 140 streams, 19,075,854 bytes, `1b3898282a5dff6e…9d69`.
  Both reproduce the VM explore's files bit for bit (its prefixes 9e62a6d4 and 1b389828).
- **Wikidata, recorded only.** The pinned Wikidata x4 wall input (`bench/wikidata.json`,
  x4 SHA-256 `0b820d14…`), as `wikidatax4-native` (48 streams from Wikimedia's own encoder), and
  its decompression (838,800,784 bytes) re-encoded the same way at 400,000-byte pieces as
  `wikidatax4-ms400k`: 2,098 streams, 54,414,935 bytes, `f93fbd93b48a141d…f9568`.
All four were rebuilt with the recipe's own code on a cloud VM before freezing.

## Method

One process per file: `stream_split_oracle --open --per-thread 8 --rounds 9 --threads 2,4,6,8,10
--compute-matched --sweep 1,2,3,4,5,6,7,8,9 --raw raw.jsonl FILE`. Each round times
`decode_parallel(c - 1)` then the split on `c` threads (the head search, grouping, decoding on
`OpenCells` and the in-order append all inside the split's clock), both outputs asserted equal to
`decode`'s. After the paired cells, each round times `decode_parallel(k)` for k = 1..9. Unpinned,
as the shipped decoder runs above one thread. Default baseline codegen, `RUSTFLAGS` unset,
toolchain 1.99.1, `--locked`, the oracle built without research features.

**Attribution (ungated):** one `examples/occupancy --features trace` run per text file and
`wikidatax4-ms400k`, threads 1,3,5,7,9 (each `decode_parallel(c - 1)`), 3 rounds. Scanner busy
S = `s.reading` × span, mean worker busy W/k = `w.decoding` × span, and
L = wall − max(S, W/k) against both occupancy's untraced wall and the oracle's paired
`decode_parallel(c - 1)` median. Occupancy streams through `BzReader::parallel_with`, not
`decode_parallel`, so L is an attribution, not an identity; its own ledger or perturbation
verdicts are recorded beside the rows and never enter the decision.

## Decision rule (C2: not relaxed after the data)

For file f and c, the 9 paired ratios r_i = split_i / decode_parallel(c − 1)_i (same round).
Their median's distribution-free interval is [r(2), r(8)] of the sorted nine (≈96%).

- **PASS** iff on `textx4-ms400k` at c = 10 the upper bound r(8) ≤ 0.85. Consequence: a build
  claim at `idea` for the scanner-bound-only production form (stream-split only where the
  scanner binds, or several scanners each taking whole streams into the one worker pool).
- **STOP** iff at c = 10 the lower bound r(2) ≥ 0.95 on both `textx4-ms400k` and `textx4-ms900k`.
  Consequence: a `frontier/dead-ends.tsv` row scoped to whole-stream splitting of multistream
  input on the i9 at these stream sizes, not to multiple scanners in general.
- **NARROW** otherwise: record, and name the cell that would discriminate.

Also reported, not gated: every c on every file; the best shipped k from the sweep and
split(c = 10) / best shipped median, so a reader can see whether a PASS against
`decode_parallel(9)` is only a pass against an oversubscribed plan; L per thread count.

**VOID** (no verdict): not the i9-10900K with 10 cores / 20 CPUs all available; dirty checkout;
a corpus hash or size mismatch; any output differing from `decode`'s (the oracle aborts); a
false stream head on a gated file; a missing paired round.

## Expected cost

About 10-15 min on the i9: corpus building (text 2 × 125 MB, Wikidata 0.84 GB compressed on
all CPUs), the five oracle files, three traced passes.
