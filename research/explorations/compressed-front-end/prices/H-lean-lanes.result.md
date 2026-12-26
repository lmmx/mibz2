# Result H: lean Huffman lanes (built, attacked and repaired)

Against `H-lean-lanes.md`, frozen at 02aa7023a and left as it was. Model cycles from traces of code that ran, thousands a block. Nothing was timed.

| | result | forecast | range | stop |
|---|---:|---:|---:|---:|
| one lane, loop (block 73; shipped 571) | 418 | 460 | 430-510 | 520 |
| two lanes, loop (blocks 73+75; shipped 560 a block) | 260 | 305 | 285-350 | 400 |
| three lanes, loop (71+73+75; shipped 553 a block) | 221 | - | - | - |
| whole stage, block 73, two lanes and shipped tables (a sum, not a run) | 335 | 385 | - | - |
| whole stage, two lanes and T's builder (run) | 280 | - | - | - |

- The whole shipped stage is 652 k on block 73. With two lanes and T's builder it is 280 k: 372 k less, which contains T's saving. At 0.0185 ms per 1,000 cycles that is 6.9 ms
  before any discount and before the cost of pairing. **Not a measurement.**
- The model may flatter it: it gives the earlier, closed pair 0.13 of the stage, where a virtual machine once measured 0.08 to 0.11.
- Not priced: blocks without a partner, the second symbol array read back from L3, the small blocks between full ones, the longer block's lone tail in a driver.
- Secondary, two lanes, loop, both blocks together: text 10+11 1,924 against 3,984; `cargo` 10+11 5,854 against 12,955 (from an earlier build with the same loop).
- Exactness, as the builder reports it: every block of eight corpora in one, two and three lanes; 36,826 damaged copies and 3,118 cuts ending at an unreadable page; 6,000 made
  codebooks. Same output, same refusal and same error bit as the shipped stage. Where a lane cannot decide, it asks the shipped stage (2 cases in all).
- The loops are assembly behind an unsafe trait: they trust the table they are given. This needs the unsafe review before any use.

## The attack: stands after repair

- **No wrong output and no memory fault** in a plain release build: some 78,000 made blocks and headers aimed at the seams (runs overshot by 0, 1 and 2, long codes and symbol 256 at a run's start, selector counts to 32,767, every prefix of small
  blocks), with every large buffer against a closed page and junk in every byte the contract leaves free; `librustc_driver`, which the builder had not used; Valgrind memcheck clean. Seven planted faults were all caught.
- **Prices reproduce**: loop 417.9 one lane, 519.7 the pair, 663.3 three; the null arm differs by 0.2%. With the shipped front run between the blocks the stage is 561 k a pair against 1,258 k, and the front itself loses about 4 k a block to
  symbols that waited (a lower bound: the model has no queueing in the shared cache). The order holds under four other sets of model rules.
- Must be fixed: damaged code lengths can make the header reader skip 57 bits where 56 are promised. A plain release build wraps and still gives the shipped error; a build with overflow checks panics, and the repository's fuzz profile counts that as a failure.
- Before any use in `src/`: the assembly builds for ELF only, and wheels are also built for macOS and Windows; no unwind information; a refused header leaves the former block's symbols in public fields.
- Closed by building them: roots of 9 bits (542 and 564 against 516 for the pair) and of 11 bits (573).
- Worth taking: the entry's length in its top byte, one slot less a lookup: 415 / 516 / 647, so three lanes come to 216 k a block.

## What pairing costs (`waves/pairing/pairing.py`, `results/pairing.txt`)

The 260 k above is for two full blocks of nearly equal length. Wikidata's full blocks alternate with tiny ones (198 of 431), so the partner matters. Mean of the loop over all 233 full blocks, by the model:

| rule | thousands of cycles a block |
|---|---:|
| one lane | 430 |
| each block with its neighbour | 393 |
| **each full block with the next full block** | **277** |
| a lane refilled at once | 268 |

- The driver must therefore pass over the tiny blocks. Pairing neighbours would throw away most of the second lane's gain.
- The end of the file, four copies and ten workers claiming in order: pairing to the last block saves 6.45 ms, stopping when a pair a worker is left 6.61, no loss at all 6.57. The rule at the end is worth about 0.1 ms.
- ~~H with T, for the whole file: about 6.5 ms, not 6.9.~~ That took block 73's 652 k as the shipped mean. Priced over 19 blocks of all sizes the shipped stage is 699 k a full block, the pair 314 k:
  386 k saved, **7.0 ms** with the end of the file (`J-join.md`). One lane alone, by the same means: about 248 k, 4.6 ms. Still model prices.

## After the repair

All six findings were confirmed. Repaired: the header reader's bit count (now a permanent test), stale data after a refusal, unwind information, assembly for ELF only (one source now assembles for Linux, macOS and Windows; **run on Linux only**). Corrected as a claim:
smaller roots do not help. Pairing: a lane can take the next block as soon as its own ends (`Decoder::each`).

| thousands of cycles a block | one lane | two | three |
|---|---:|---:|---:|
| loop, blocks 73; 73+75; 71+73+75 (shipped 571) | 417 | 257 | 216 |
| stage as run, header and tables included (shipped 645-652) | 438 | 277 | 235 |
| stage, mean of the file, from 53 of 233 full blocks (shipped 680) | 465 | 314 paired, 304 refilled | 278, 265 refilled |

- `J-join.md` has 314 for the paired stage and 699 for the shipped one, from another sample of 19: the same for the new stage, 19 more for the shipped one. The saving is therefore 366 to 385 k, not better known than that.
- Exact in all 79 runs: every block of eight corpora, 60,000 headers, 150,000 blocks aimed at run ends, damaged copies, closed pages on both sides, overflow checks on, memcheck clean, 14 planted faults caught.
- Kept: seven slots a lookup. Lost: a fourth lane (218 a block against 216), five lookups a refill, fetching roots ahead, the length in the top byte.
- Three lanes are worth another 36 to 39 k a block (0.7 ms by the rate) and cost a third symbol buffer and a longer claim. Not in the join; it was forecast with two.
