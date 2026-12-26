# The ordinary route: text and binaries (secondary targets)

Read `FACTS.md` first for the machine, the rules and the pricing. This is what differs for blocks that the rank-writing front refuses, which is
nearly all of text and binaries (49 of 52 blocks of the text corpus, 35 of 39 of `cargo`, 147 of 170 of `librustc_driver`).

## The pipeline there

1. Huffman as on Wikidata (`src/huff.rs`, `src/block.rs`): a byte a symbol.
2. `runs::front_compact` -> `front_avx2_u8` (`src/runs.rs`): two bitmaps, then one literal at a time: rank under 32 by the two-register list move, others by an
   out-of-line shift of the list by 32-byte steps; a **record** of two bytes (length 1 to 127, byte; longer runs in pieces) for each run and `cnt[byte] += rows`.
   (Blocks with few run symbols take `mtf::mtf_compact`, which writes the column itself.)
3. `runs::fill_avx2_trusted`: for each record, 8 or more LF entries `next[byte]++ << 8 | byte` into a table of n u32 (3.6 MB).
4. `bwt::room_segments`: many-lane walk over that table, bound by memory. Then the RLE1 scan, copy and CRC in the finishing job.

## Stage prices (model of the i9, one full block each; `results/secondary-stages.txt`)

| | text, block 11 | cargo, block 11 |
|---|---:|---:|
| symbols, literals | 321 k, 163 k | 607 k, 447 k |
| Huffman: header and tables | 0.21 M | 0.27 M |
| Huffman: lookups | 1.93 M, 14 k mispredicts | 6.33 M, 44 k mispredicts (1.3 M cycles in codes over 10 bits) |
| MTF front to records | 1.64 M, 17 k mispredicts | **8.58 M, 174 k mispredicts** (19.2 cycles a literal) |
| fill of the LF table | 1.44 M, 29 k mispredicts | 2.60 M, 22 k mispredicts |
| walk, RLE1 scan, copies | 6.3 M | 4.7 M |
| front end's share of the block's plan | 33% | **68%** |

The walk is priced for one worker and an unloaded memory; at ten workers it is dearer and the shares fall. In `cargo`'s front, the branch "rank under 32" misses
119 k times and "rank under 64" 45 k times a block.

## Counts a block (means over the blocks that take this route; `results/census-*-ordinary.txt`)

| | text | cargo | librustc_driver |
|---|---:|---:|---:|
| symbols | 360 k | 549 k | 564 k |
| literals (runs) | 201 k | 416 k | 416 k |
| rank under 16 | 85% | 53% | 58% |
| rank 16-31 | 9.8% | 10.3% | 10.5% |
| rank 32-63 | 4.3% | 10.2% | 9.9% |
| rank 64 and up | 0.8% | **26.5%** | **21.3%** |
| width 1 | 55% | 79% | 77% |
| width over 16 | 3.2% | 1.0% | 1.1% |
| symbols a 10-bit lookup (3 at most) | 2.16 | 1.45 | 1.51 |
| code bits 8 or more | 6.2% | 31% | 25% |
| selector runs, share of one group | 4,127, 67% | 5,269, 61% | 5,109, 60% |
| alphabet | 101-200 | 256 bytes in use in 97% (symbol 256 occurs: position 255 of the list) | 256 bytes in all |

## Two facts from wave 1 that were only level on Wikidata

- **Positions traced back.** In a window of W literals, a literal's byte is found by carrying its list position p back through the moves before it: `p -= (p <= r)`
  for each earlier rank r, two vector operations for 32 literals at once, whatever the ranks are; if a move put that very byte at the front, p falls below 0 and
  its value names the earlier literal it repeats. No branch, no list in registers. It was checked on all 233 Wikidata blocks.
- **Dense arrays.** Widths and ranks of the literals come out of one vector pass without a branch (about 60 to 120 k cycles for 104 k symbols).
