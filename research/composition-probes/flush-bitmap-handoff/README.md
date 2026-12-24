# Building the front's bitmaps as Huffman flushes

**Verdict: STOP.** The front's first pass over the symbols can be removed exactly, by classifying each
staged chunk as Huffman copies it out. It saves nothing: the flush costs as much as the pass it
replaces. On Wikidata Huffman plus the `front-ranks` front (#3940) takes 0.9923 (default) and 1.0065
(JCC-32B) of today's time, against a bar of 0.970.

[CONTRACT.md](CONTRACT.md) was committed before any timing. The code is pinned to `c92ce3b1`, #3940's
head. All timings are from one shared VM (4-vCPU Xeon at 2.1 GHz, one pinned core), not the i9.

## What was built

`Huff::decode_run` stages about 1,000 symbols in L1 and copies them to `SymBuf`. The front then rereads
all of `SymBuf`, 64 symbols at a time, into two bitmaps. The probe classifies every newly completed
group of 64 straight after that copy, while the bytes are in L1. The lookup loop, the table entries and
the front's walk are unchanged, and the front starts with its bitmaps already made.

## Exactness

- 565 blocks of five corpora: same symbols, side list, block-end bit and bitmaps as production. On the
  232 Wikidata blocks `front-ranks` takes, the same strips, queues and totals; on 206 blocks of the
  records route, the same records and counts for all, and on those 232 too.
- 30,000 truncated or bit-flipped blocks, 6,000 a corpus, in each build: same error or same symbols,
  and the same bit position.

## Timing

Paired medians of 15 rounds, default / JCC-32B. Single rounds are wide, often 20% either way.

| measure | Wikidata (232 `front-ranks` blocks) | text (53 blocks) |
|---|--:|--:|
| Huffman + `front-ranks` with flush bitmaps | 0.9923 / 1.0065 | none taken |
| the same, second run | 1.0120 / 0.9881 | |
| Huffman + shipped front with flush bitmaps | 1.0048 / 1.0170 | 1.0146 / 1.0153 |
| Huffman alone with flush bitmaps | 1.0321 / 1.0370 | 1.0227 / 1.0336 |

On Wikidata the flush adds 1.4 / 1.8 ms to Huffman, and dropping the pass takes about 0.7 / 1.3 ms off
the shipped front, of a 259 / 265 ms one-thread block worker. So even a flush that cost nothing would
save 0.3-0.5% of the worker. That is why the contract's one allowed repair (one load for both the copy
and the classification) was not spent: it could not reach the 1% the rule asks for.

`random` and `records` never read the bitmaps, so for them the flush is pure cost: 1.008-1.073 of
Huffman, over the 1.005 allowed.

## What any handoff could save on `front-ranks`

The 22 December bound was taken on the record-writing front. This one is on #3940's front, which writes
neither records nor Open's first pass. Share of the whole one-thread block worker, first run then
second:

| supplied free | default | JCC-32B |
|---|--:|--:|
| symbols and both bitmaps, no copy to `SymBuf` | 0.94%, 0.80% | 0.98%, 1.01% |
| a finished `(rank, run length)` pair for each literal | -0.35%, 0.22% | 0.82%, -0.30% |

The registered runs are all under 1%; one repeat of the first row touches it. The pairs save no more
than the bitmaps, so extracting run lengths is not what limits this front. The downstream needs one rank
and one width a literal, and the present bitmaps already supply the width in a few instructions.

## Scope

- This closes bitmaps built at the chunk flush, and pairs or bitmaps handed to `front-ranks`, as routes
  to a 1% whole-decoder gain. It corrects one earlier inference: bitmaps from Huffman need not cost the
  18-19 ms measured when they were built inside each lookup. They cost 1.4-1.8 ms here.
- The worker in the denominator writes run records; `decode_parallel`'s own worker differs slightly.
- An i9 has a 256 KiB L2, so rereading a large block's symbols may cost more there. That is unmeasured.
  Wikidata's Open blocks average about 107,000 one-byte symbols, which fit.
- Reopen for a change to the list moves or the queue writes, not for another symbol format.

## Files

`build.sh OUT` overlays the pinned source and builds both layouts; `overlay.py`, `probe_block.rs` and
`probe_runs.rs` are the probe. `OUT/t-default/release/examples/flushbits FILE.bz2 15` checks, then times.
`results/` holds every run. Wikidata is the pinned corpus; the others are `ab gen DIR 16`.
