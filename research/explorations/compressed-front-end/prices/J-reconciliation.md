# J against the outside proofs and audits (appended; `J-join.md` and `J-protocol.md` stay as frozen)

Five branches were worked out from 7b5b542af by another party. They are read here at these commits and nowhere else:

| branch | commit | what it holds |
|---|---|---|
| `research/cfe-lanes-semantics` | 7fc4c243 | the lanes' bit register, run ends and output, in Lean, with a Rust twin over 675 blocks |
| `research/cfe-tables-kraft-headers` | 89836189 | code tables, the header reader, the most second-level cells |
| `research/cfe-dense-front-refinement` | 4bba907b | the dense front against the shipped one |
| `research/cfe-diff-oracle-counterexamples` | ae9250dd | inputs that break a kernel or could |
| `research/cfe-interface-price-audit` | b192d802 | the price model, pairing, what stands in which cache |

No theorem is marked as assumed in any of them (searched for `sorry`, `axiom`, `native_decide`: only in comments). The theorems are about models of the code. What ties them to
the assembly is their Rust twins' runs and ours. They were made for the kernels at 7b5b542af; **the lanes' loops, the root entry's byte order, the dense front's loops and the
way that lanes are refilled have changed since**, so each finding is put to the present code below and none is taken over.

## Finding by finding

"Join" is the decoder copy that `join/make.py` writes. It is still being built; these rows are read again when it is done.

| # | finding | at 7b5b542af | kernels now | the join |
|---|---|---|---|---|
| 1 | `Dense::front` alone takes blocks that `runs::ranks::admits` refuses. `librustc_driver`'s block 149: 35 stand-ins read as ranks; a byte twice in the alphabet: panic | reproduced: their test passes, which asserts the fault | **mended**: `front` asks `admits`, and for BMI1, before anything else | never had it: `Front::front` is the one caller of `attempt` and asks `admits` first; `attempt` is `unsafe` and says so |
| 2 | the reader of code lengths skips 57 bits of 56 | reproduced (a panic with checked arithmetic, else harmless) | **mended**: at most 56; all alignments, 0 to 1,000 steps, tested | has the mended reader |
| 3 | a refused header leaves the last block's symbols in a `Block` that is used again | reproduced | **mended**: both buffers emptied before the header is read | cannot arise: a refused block gives `None`, and there is no `Block` |
| 4 | the refill bound `64 + 17` has nothing to spare: 53 bits used before the fourth lookup, reached in real files | – | kept. The loop meets the bound in one place only: a code of 17 bits that ends a run, for the next run reads the register again and keeps no bit past the sure ones. Within a run 47 bits are left and not 39. A first test of long codes within runs passed at `64 + 18`; the present one puts them at the runs' ends | same source file |
| 5 | a store of 4 bytes may pass the last symbol by 4; places of symbol 256 fit | – | kept (`SLACK` = 4, `MAX_OUT` places where the alphabet is 258) | kept |
| 6 | the run end reads 8 bytes before `inp`; sound because a header comes first | – | kept: `read` refuses a block that ends past the input, and its contract says that the bit is past byte 8 | kept |
| 7 | BMI1 is used and `admits` does not ask for it | – | asked for beside it | `able` asks for AVX2, BMI1, BMI2, LZCNT, POPCNT once, when a worker's front is made |
| 8 | a paused lane goes on by `go(at())` before the loop or the slow path sees it | – | kept (also where a lane is refilled) | kept: those left go through `run` again |
| 9 | the most second-level cells are 2,294, not 4,352 | worked out again here another way (all splittings of 258 codes in order): 2,294 | change ready, see below | follows the kernels |
| 10 | `tables/README.md` says that over-subscribed sets are refused | true of the text | the builder takes them, and the README says so since its repair | same builder |
| 11 | symbols 256 and 257 pass 16 bits in a cell, so the marks written over them are needed | – | kept | kept |
| 12 | overlapping `&mut` to the front's state | – | one pointer since the repair | same |
| 13 | after symbol 256 the loop always refills, needed only from 17 bits on | – | not taken: 390 symbols a `cargo` block, no Wikidata block has one | – |
| 14 | 87% of neighbouring pairs lose by pairing, for one of two is tiny | agrees with `results/pairing.txt` by its other fit | – | pairs a full block with the next full one |

**New, not in the audits.** `dense`'s strip loop asks for 15 general registers. A compiler that keeps the frame pointer has 14, so the kernel, and with it the join, does not
compile in Cargo's `dev` profile or with `-C force-frame-pointers=yes`. A decoder with this in it could not be built by a plain `cargo build` of any program that uses it.
The repair takes a constant out of a register (one more instruction a strip, about 3,200 a block): both builds then pass. In the kernel and the join since 27 December.

## Permanent tests

`counterexamples/` has every input above as a test that must hold: header steps at all alignments, refused blocks between sound ones in one to three lanes with buffers used again, twelve kinds of
bad header, every cut, symbol 256 about group ends, tight registers, the 2,294-cell table, `librustc_driver`'s block 149, admission, strips at the most, rows about 2^16. `mutants.py` takes each repair out again in a copy and
asks that the right test fails. `cfe-counterexamples DIR` writes the made blocks as files, and `join/tests/made_files.py` sets them first, last, between sound blocks and next to one another, with their right checksums.

**Corrected 27 December.** This place said that the joins J and J1 agree with stock on 199 such files, "error for error". True, and worth little: the script (`whole.py`, now deleted) wrote a zero checksum into every file, so stock and join alike ended in an error
that the shipped decoder reports after the attempt has failed, whatever the lanes had made of the blocks. The join's builder found it. `made_files.py` gives every block its checksum: 133 files, of whose 1,064 lines 528 are bytes decoded without falling back. The tests inside
the kernels and the join (`cargo test`, `mutants.py`, `join/tests/faults.py`) never rested on that script.

## Prices

All are model prices, thousands of cycles a full Wikidata block unless said otherwise. Nothing was timed.

**Smaller tables.** Priced by `lanes/price.sh`, blocks 73 and 75 (stage: header, tables, loop):

| | one table, bytes | seven and the run list | stage, one lane | stage, two lanes | tables alone |
|---|---:|---:|---:|---:|---:|
| as it is | 13,824 | 240,792 | 437.4 | 277.3 | 9.2 |
| 2,294 cells | 9,984 | 213,912 | 437.1 | 277.4 | 9.3 |
| and without `limit`, `base`, `perm` | 9,216 | 208,536 | 436.3 | 276.9 | 8.9 |

The bound alone changes no price: cells that no code reaches were never touched. The arrays are worth 0.3, under a hundredth of a millisecond. They are dropped all the same: the end symbol's code and length take their
place (8 bytes), `walk` then reads what the loops read, and a worker keeps 64 KB less. Equal to libbzip2's arrays at every length's first and last code on Wikidata's 1,796 tables and 20,000 random sets, 4,938 over-subscribed. In the kernels since 27 December.

**Counting symbols.** The audit read `count(syms)` as a pass over every block. The present front takes the literals from its own pass; `count` runs only where a worker's buffer has to grow, once or twice a file. Nothing is left to save, and nothing is added for it.

**Corrections to the forecast.** `waves/pairing/audit.py` works the audit's figures out again from the same prices.

| | audit | here | what it does to `J-join.md`'s 738 saved a block |
|---|---:|---:|---|
| the priced blocks are larger than the mean (123,507 symbols for 107,171), and header costs were not fitted | −6.6 | −5.1 | −6.6 taken |
| end of the file and unequal pairs, by the second fit | −0.30 ms | – | corrects the 6.61 ms of `results/pairing.txt`. `J-join.md` did not use that figure: its 314 comes from the second fit, unequal pairs included. Taken in the lower case only, or it would count twice |
| the second block's symbols come back from the third level | 49.6 "MiB" on x4 | 47.4 MiB (49.7 MB), 833 lines a block | the forecast has 4 for it, 5 cycles a line. At 14 cycles a line 12, at the model's full 55 without any prefetch 46. −8 taken, −42 in the lower case |
| chunks: 3.19 more a block, at most 7 | 6.4 KiB | – | already in F's traced price; what reads them later is the meter's to say (stop rule: 15) |

| | saved a block | by 0.0185 ms | less a quarter |
|---|---:|---:|---:|
| frozen | 738 (660-755) | 13.6 ms (12.1-13.9) | 10.2 ms |
| **reconciled** | **723** (689-738) | **13.3 ms** (12.3-13.6) | **10.0 ms** |

(0.1 ms is off each wall figure for the end of the file, and 0.3 more in the lower case.) The stop rules stay where they were: less than 600 saved over the sample, or a later stage dearer by more than 15.

The meter's figures for the join replace this table's when they come. They hold the readback at the model's rate for the second level's misses, not the cost of ten workers sharing the third level: the model has none for that.

## First price of the join itself (interim, 26 December 23:10)

`results/join-interim-model.txt`: the join with the two changes above, by the meter, on the frozen sample's 15 pairs. The join's builder has not ended and no independent review has been made, so **this decides nothing yet**.

| a full block, thousands of cycles | shipped | join | saved | frozen forecast |
|---|---:|---:|---:|---:|
| Huffman | 706.8 | 319.7 | 387.1 | 385 (699 to 314) |
| front | 800.7 | 443.9 | 356.8 | 357 (795 to 438) |
| all later stages and the pool | 2,563.6 | 2,572.1 | -8.5 | -4 |
| **all** | **4,071.0** | **3,335.7** | **735.4** | **738 (660-755)** |

- Stop rules, frozen: less than 600 saved: no, 735. A later stage dearer by more than 15: no, the most is 2.1 (constructor, wiring).
- **The sample is 3% larger than the file** (110,462 symbols a block for 107,171; 67,226 literals for 64,985). Fitted to the file the saving is **717** (715 to 719 by three fits; a block's residual is 25 to 28). The reconciled forecast above had 723.
- The second block's symbols: the join's Huffman stage has 1.3 more misses of the second level a block than the shipped one (thousands; 4.5 for 3.2), and its front none more. They are in the figures at the model's rate. What ten workers do to one another in the third level is not.
- 717 a block is 13.3 ms by the rule of 0.0185, 13.2 less the file's end, **9.9 ms with a quarter off. A model's figure, not a physical one.**

## What the meter can resolve (26 December, before any verdict on the join)

Stock against itself, built three more ways (`join/results/null.txt`, `shift.txt`):

| null | Wikidata, k cycles a block | h06 |
|---|---:|---:|
| the same build in another directory | 0.0 | 0.0 |
| functions placed in another order, seed 1 | +4.5 (-0.2 to +9.5) | +3.7 |
| the same, seed 2 | +4.1 (-3.8 to +8.7) | +3.8 |
| the stack moved by 16, 40, 2,000 bytes | spread 2.8 to 9.4 over four pairs | |

- A difference under about **5 k a block on a set's mean**, or 10 k on one pair, says nothing. The join's 735 and the 15 k rule for later stages are well outside that; the 2.1 k it adds to the constructor is inside.
- The frozen test of the combinations, |I| < 10 k, is a difference of differences of four builds. It is close to the limit: an |I| of 10 to 15 k would not show an interaction, nor would one under 10 k exclude a small one. The rule stays as frozen; this is how its answer must be read.
- b2v9 and LB64 through this meter come to within 0.05 points of the ratios their own branch published (plan and finish together).
- Counts of b2v9 and LB64 copied from `join/results` before 22:27 UTC on 26 December are superseded: masked stores had been booked as instructions.
