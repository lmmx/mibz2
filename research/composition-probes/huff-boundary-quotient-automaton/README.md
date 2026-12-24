# Codeword boundaries from a byte-stepped automaton

**Investigation** `decoder-composition--huff-boundary-quotient-automaton`, 24 December 2026.
**Outcome: STOP** at the frozen ceiling step ([CONTRACT.md](CONTRACT.md)). The representation
is exact and small; the decoder built on it is slower than the shipped kernel even with its
tables built for free.

## The representation

`Huff::decode_run` learns where the next codeword starts by reading the current one: shift,
root-table load, shift, about 7 cycles a lookup in one chain. The start position needs less
information than the symbols do. At a bit boundary, all that matters is how many bits of the
codeword in progress remain, as a function of the bits to come. Canonical order makes every
code-tree node constant in that respect unless a length boundary falls strictly inside it, so
the residuals number O(Lmax) instead of one a symbol: **22.0 states a table on average on
Wikidata**, 36.8 on text, 26.3 on records.

A stream byte's whole transition then fits one `u64` of 16 nibbles (15 states and an absorbing
"unknown"), 2 KiB a table. Applying it is a register shift and a scale, 2 cycles a byte, and its
load address is the stream byte itself, known in advance. Between two automaton states the exact
first and last bit of a *cell* of 2 to 5 bytes are known. The cell is shifted out and padded with
ones; the all-ones codeword is the longest, so fewer than 10 padding bits hold no codeword when
the code is incomplete or its longest code has at least 10 bits, and the unchanged 10-bit,
three-symbol lookups stop at the cell's end by themselves. (Tables with a shorter complete code, 0.2% of Wikidata's symbol groups, keep
production's loop.) One comparison (bits consumed against
cell length) catches unknown states, long codes, the end symbol and cells needing more lookups.
Those restart from the cell's known start through production's paths.

How it meets the earlier obstructions: the root load leaves the block-long chain (#3723); entries
keep three symbols and there is one cursor (#2198); nothing is speculative and the added table's
loads are off the chain (#3475). It met a different one.

## Results

Exact against production's kernel on all 562 blocks of Wikidata, text, random and records, and on
9,000 truncated or bit-flipped blocks (result, bit position, live bits and flushed symbols; after
an error the undelivered staged chunk differs with batch size and is discarded by callers). No
damaged case raised `BadHuffmanCode`: these tables are complete.

Paired median of arm/production, tables built outside the timer. `Bxy`: cells of x bytes, y
lookups, safe Rust. `Oxy`: the same with packed entries and unchecked bounds, a diagnostic only.

| input | B23 | B34 | B45 | B46 | O23 | O34 | O35 | O46 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Wikidata, 15 rounds | 1.139 | **1.110** | 1.146 | 1.155 | 1.207 | 1.209 | 1.270 | 1.243 |
| text, 15 rounds | 1.403 | 1.369 | 1.411 | 1.436 | 1.478 | 1.467 | 1.560 | 1.556 |
| synthetic, codes to 6 bits, one-bit codes allowed, 101 rounds | 1.469 | 1.408 | 1.507 | 1.374 | 1.367 | 1.304 | 1.141 | 1.062 |

The bar was 0.94 on Wikidata. The JCC-32B build and paid construction were not timed, because
the first step already failed. Rounds spread widely on this shared VM (B34 on Wikidata 1.004 to
1.290) and its pilot medians moved between 1.08 and 1.32; no arm's Wikidata or text median was
below 1 in any run.

Two later diagnostics redraw the symbols from the real Wikidata tables with no one-bit code and no
code above 6 bits, so that at most 0.33% of cells fail (0% in the wider cells):

| input | A | B34 | O34 | O46 |
|---|---:|---:|---:|---:|
| one endless run, codes to 4 bits, two repeats | 1 | 0.771, 0.787 | 0.745, 0.760 | 0.764, 0.786 |
| one endless run, codes to 6 bits, two repeats | 1 | 0.854, 0.867 | 0.822, 0.838 | 0.836, 0.854 |
| the blocks' real run lengths (35 blocks), three repeats | 1 | 0.941, 0.987, 1.007 | 0.981, 1.060, 1.085 | 1.028 (one) |

The first real-run repeat had 25 rounds and is only recorded here; the others are in
`results/failure-free-real-runs.txt` (41 rounds) and `results/failure-free.txt` (101).

## Why it loses

- **The chain does break.** On one long run with no failed cell the cells take 0.75 to 0.87 of
  production's time. The latency diagnosis of 19 December is right, and boundaries known
  independently of the lookups do release it.
- **Real runs are too short.** Wikidata's coalesced runs average 132 symbols, about 20 cells.
  Each run pays to seed the automaton and to finish its last symbols on the ordinary chain. With
  real run lengths and still no failures, the gain falls to between nothing and 6%, before
  building any table. That already misses the 0.94 bar.
- **Cells fail.** On the real symbols 7.6% of B34's cells fail on Wikidata and 12.1% on text:
  unknown states, long codes, and cells one lookup short. A block fit puts one failure at 24 to
  30 ns on Wikidata, against 7 to 9 ns for a whole cell; the text fit was unstable.
- **There is little issue width to spend.** O34, the leanest three-byte cell, executes 74
  instructions for about 6.4 Wikidata symbols; production's batch executes 80 for about 8.4. At
  perfect four-wide issue 74 instructions take 18.5 cycles against about 21 for production's chain
  over the same bits, so an i9 core offers less room than this wider one.

Cheaper failures (finishing a cell in place when its end is known) would not rescue it: the
real-run diagnostic already makes every failure free. A successor would have to make the start and
end of a run nearly free as well. The two-cursor probe of 4 December, whose free oracle split
reached 0.875 to 0.89 only on runs of 200 symbols or more, met the same limit.

## What remains usable

The quotient automaton itself: an exact boundary finder over canonical prefix codes with a 2 KiB
table and no symbol table. It suits a consumer that needs codeword boundaries without symbols, or
a canonical code used for thousands of symbols at a stretch instead of 50 to a few hundred.

**Limits.** One Emerald Rapids VM (about 2.8 GHz), no hardware counters, no i9 run. Table
construction was never optimised or priced.

## Reproduce

The Rust harness is not on master; it is pinned at
`6a4b3e9b8b75be1228f50f924e5bb16b1c4ec144` in `research/composition-probes/huff-boundary-quotient-automaton/screen/`
(kept by this contribution's pull request). It uses the captures described in the README of
`research/explorations/hot-loop-chain-huffman/` at `2c2f5bb8cd`.

```sh
cargo build --release
S=target/release/hlc-huff-screen
$S 15 A,B23,B34,B45,B46,O23,O34,O35,O46 wikidata.dump text.dump   # results/ceiling-default.txt
SYN=6 $S 101 A,B34,O34,O35,O46 wikidata.dump                      # results/no-failure-ceiling.txt
SYNMIN=2 SYN=6 $S 101 A,B34,B46,O34,O35,O46 wikidata.dump          # results/failure-free.txt
SYNRUNS=1 SYNMIN=2 SYN=6 $S 41 A,B34,O34 wikidata.dump             # results/failure-free-real-runs.txt
CENSUS=1 $S 0 A wikidata.dump                                     # results/census-*.txt
MUT=9000 $S 0 B23,B34,B45 wikidata.dump text.dump records.dump    # results/damaged.txt
```

Captured inputs: `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`;
the others are `ab gen` at `a3dff72abe`.
