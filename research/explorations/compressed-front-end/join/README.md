# The joined front end in the decoder

`make.py` writes a complete decoder source tree with the lean Huffman lanes (`../lanes`), their fast tables (`../tables`) and the
dense literal front (`../kern`) in `placed::contiguous`, the route of the public `decode_parallel`. The base is commit 29ce1ebc829a,
the same as in the constructor comparison (b2v9, LB64). How the result is judged was frozen before the code: `../prices/J-join.md`
and `../prices/J-protocol.md`. **Nothing here was timed, and no price here is a physical result.**

    python3 make.py                      arm J, two lanes          target/cfe-join/src-j
    python3 make.py TO --lanes 1         arm J1, one lane, no pairs
    python3 make.py TO --on b2v9.patch   J on top of another arm's patch
    python3 make.py TO --marks           with the stage marks of ../shipped and examples/joined.rs, for ../sim
    python3 make.py TO --probe           checks every block's front against the shipped one (needs --cfg join_census)
    python3 make.py TO --kernels DIR     with the kernels of another directory, to try a change to them
    python3 make.py --stock TO [--marks] the base alone
    python3 make.py --patches            patches/{j,j1}.patch and patches/digests.json

The kernels are read from their own directories when `make.py` runs, so a repair made there arrives by running it again. It stops
if any place that it edits is not found. `patches/digests.json` has the SHA-256 of each source tree (as `identity` in the constructor
comparison's `i9/arms.py` computes it), of each kernel file and of each file here.

`make.py` changes two things of the code in its copies, unless the kernel has the first:

- `declined` in `dense.rs` asks a cheap question before it counts long runs. The count runs for the first block of every worker, where the queues' buffer is
  made, and took 3,000 k model cycles on blocks with 65,536 run symbols or more: 9 of the first 20 full blocks of h06, none of
  Wikidata's first 20.
- The loops of `lanes.s` get their names from a static of the crate's build (`sym HERE` in `global_asm!`, and in the `asm!` that takes a loop's address), symbols and
  labels both. So a program can hold two copies of the crate, two versions or one from two sources, with any link-time optimisation (`tests/two_copies.py`).

## What a worker does

A candidate block is *full* if the next candidate, or the end of the input, is 65,536 bits or more away, and it does not have all
256 byte values. A worker claims the next candidate. If that is full, it takes the next full one with it, and the tiny block that may lie between
them, as one range `first..=last` of the pool's queue (`src/claim.rs`), three blocks at most, but only

- while more than one pair a worker is left (one worker always pairs),
- while the second block is inside the window, 4 blocks a worker from the first unfinished one, and
- if nothing else lies between: a large block with all 256 byte values, or a second tiny one, ends the claim. That is work for the others.

It reads the Huffman symbols of both full blocks in one loop. Then it plans the claimed blocks in order: the first block's
front and constructor, any tiny blocks, the last one's. It publishes each as soon as it is planned.

**Nobody waits for a waiting worker.** A worker asks the pool for work only when everything it claimed is published, also while
some block has no room in the output (`need`). So each candidate before `next` is planned or in the hands of a running worker, the
first in the queue always gets there, and an epoch that did not fail ends without a gap. A claim is given up early only once the
attempt has failed. The order of publication does not matter: plans and buffers lie at their block's index, and only the first
unfinished block is given its place in the output. A panic, or a block that cannot be planned, cancels the pool as before.

**The window.** Where a writer flushes, a tiny block follows most full ones. 40 candidates are then 20 full blocks, one pair a
worker, and in a simulation of the pool's order (`tests/order.py`) workers waited where they do not today. So a tiny block right
behind a full one does not count for the window. Its buffers are kept apart from the full blocks', or they would all grow to
a full block's size, and its bytes are put into a buffer of about their size. Every other tiny block counts as before. **Few bits can hold many bytes**,
so the tiny blocks go uncounted only while those that wait hold at most 256 KiB a worker together; past that every block counts, as shipped. On Wikidata and h06 they
hold under 2 KB a worker and the bound is never met. What memory this leaves is in "The independent check".

**Tiny blocks go by one lane** if the file has a full block at all. That is somewhat dearer than the shipped reader. Adding tiny block
74 between Wikidata's blocks 73 and 75 costs 7.5 k model cycles before the constructor in the joined tree and 4.9 k in the base, of which Huffman 5.6 k and
-1.6 k: these are differences of whole runs, so they are good to a few thousand cycles only. It is done for memory: the shipped reader
reserves 900,100 bytes for symbols, and a worker that never asks it does not need them. With it in use the peak on Wikidata at ten
workers was 4.0% above stock in one run and 5.7% in another, and the protocol stops at 5%. Their front stays the shipped one.

**Blocks with all 256 byte values** go the shipped way from the start. Only they have a symbol 256, and for its places a lane would
reserve 3.6 MB. In executables that is most blocks (34 of 39 in `cargo`, 148 of 170 in `rustc`), which therefore gain nothing.

## Every way back to the shipped code

| what | then |
|---|---|
| no AVX2, BMI1, BMI2, LZCNT or POPCNT; kernels without AVX2; not x86-64 Linux; Miri; feature `front-ranks` off | no lanes, every claim is one block, and the window counts as shipped |
| all 256 byte values, or no full block in the file | shipped reader and front |
| header that the lanes' reader does not take, a code that does not exist, more symbols than the selectors cover, an end past the input | shipped reader from the block's first bit, which decides what is wrong; the other block keeps its symbols |
| block not admitted by header and tables, or declined by the dense front | the records front, as when the shipped rank front declines |
| fewer than 65,536 rows, or declined by the constructor | the records front, as shipped |
| a block that cannot be planned | the attempt fails; the public call decodes the shipped way and reports its error |

## What the constructor reads

Queues, strips, rows, thin and thick tables, heads, links, cuts, mark and counts are in the shipped structures (`Ranks`,
`PrefixQueues` and the scratch buffer) and in the shipped format: chunks of 1,008 ranks at a stride of 1,024, a cut at every 65,536
retained rows. `--probe` compares all of it for every block. One thing differs: the dense front gives every byte of the alphabet a chunk at
once and leaves chunk 0 unused, so chunk numbers differ and somewhat more chunks are used. The constructor's tape begins after them
and is a little shorter. Of the 695 chunks there are at level 9 the check counted at most 298 in use (392 blocks of Wikidata, h06 and the binaries). At level 1 there are 304, and a block that needs 302 or more
may have too little tape and lose the constructor where the shipped front would just have kept it: it then goes the shipped way, with the same bytes. The queues and strips are swapped, not copied. Links, one or two cuts of 1 KB and three tables of 1 KB are copied, 4 to 7
KB a block; that is inside the front's price below and was not priced apart.

## Results

Run on a shared virtual machine that is not the target, on trees `4c1f45b8…` (J) and `64c70275…` (J1). The final trees, `49d86c4a…` and
`1cf773be…` in `patches/digests.json`, have one statement more, against a warning where the feature `front-ranks` is off. It makes no code: the
release programs of both pairs of trees have the same machine code, byte for byte, and differ in line numbers.

**Same as stock.** Each comparison is with the stock source built the same way, by the direct route (which also shows whether the
fallback was used) and by the public one. Zero lines differ in all of these:

| what | J | J1 | J on b2v9 | J on LB64 |
|---|---|---|---|---|
| whole files: Wikidata, joined twice and four times, h06, the eight of `corpora/other`, 12 files of mixed levels, 30 small ones | 540 cases, at 1, 2, 3, 4 and 10 threads | 454 | 454 | 454 |
| damaged files (`run.py damage`) | 5,000 | 1,000 | 1,000 | 1,000 |
| made blocks in files with right checksums (`made_files.py`) | 1,064 lines, 528 of them bytes | the same | the same | the same |

J1 and the two compositions ran the whole files at fewer thread counts, and without the joined Wikidata files, `records` and `random`.

**Made files.** `tests/made_files.py` sets the made blocks of `../counterexamples` into whole files with their right checksums, cut at their last bit; 12 of the 22 made blocks
are then sound, and it fails if they do not decode. (An earlier script there, `whole.py`, wrote wrong checksums: every line was an error whatever the lanes did. It is deleted, and its "0 differ" is no evidence.)

**The crate's tests.** Library: 379 of 379 pass on J, each test in a process of its own. On stock 357 of 358 passed and one, `room_walk_crafted_permutations`, was
stopped at 280 s; run again without that limit it passed. Integration tests (`--tests`): the 27 programs give 93 passed, 0 failed, 2 ignored on J and on stock.
`cargo test --test '*'` was not used: one test there needs a feature that is off.

**Own tests**: 21, all pass. `tests/faults.py` plants 14 faults: 13 fail the test that is meant for them and
one (the rest of a claim dropped) makes the pool wait for ever, as it should. A
fault that no test sees: a block that a lane has read is read again by the shipped reader. Output stays right and work is lost; only the counts show it.

**Memory checker**: valgrind's memcheck on five small files, 60 damaged ones and four of the made ones: no errors. It cannot see an overrun
that stays inside a buffer.

**Which way the blocks went** (`run.py census`, one worker):

| file | pairs | alone | tiny | all 256 values | dense front took | not admitted | declined | constructor took |
|---|---|---|---|---|---|---|---|---|
| Wikidata | 116 | 1 | 198 | 0 | 232 | 0 | 1 | 232 |
| h06 | 68 | 0 | 6 | 0 | 136 | 0 | 0 | 136 |
| cargo | 2 | 1 | 0 | 34 | 3 | 1 | 1 | 3 |
| rustc | 11 | 0 | 0 | 148 | 21 | 0 | 1 | 20 |
| text | 26 | 0 | 0 | 0 | 0 | 51 | 1 | 0 |

With ten workers Wikidata has 106 pairs and 21 alone (it varies from run to run). What the constructor reads was the same as the shipped front's for every block that the
dense front took, 100 made blocks and 155 blocks of 300 damaged files among them.

**Memory**, most bytes allocated at once beside the input, five runs each (one worker: one run), stock against J:

| file | 1 worker | 4 workers | 10 workers |
|---|---|---|---|
| Wikidata | +0.9% | +1.5% | +2.1% |
| Wikidata four times | +0.3% | +0.9% | +1.4% |
| h06 | +0.6% | +0.9% | +0.4% |
| text | +2.8% | +3.5% | +3.6% |
| cargo | +2.3% | +2.4% | -0.9% |
| rustc | +1.7% | +2.5% | +0.3% |
| records | 0 | 0 | +0.7% |
| random | 0 | -0.1% | -0.1% |

These are medians. The peak depends on how the threads fall: J's highest run against stock's lowest is above 5% for text (8.2% at 4
workers, 6.0% at 10) and cargo (12.1% at 4, where stock's own runs are 7% apart). The output is in both numbers; it is most of them.

A worker keeps: two rooms of 7 tables and 18,003 selectors (208,536 bytes each: 7 x 9,216 + 18,003 x 8), the dense front's state (37,504 bytes), the table builder's
scratch (16,512 bytes), 3,584 bytes for the rest, and two buffers for symbols, as long as the blocks' symbols. The shipped reader has no third one of its own any more: it takes
the largest of those two. One plan more is in work while a pair is. On text at ten workers the memory held by the process grew by 7.3% (142.5 to 153.0 MB) and its peak of live bytes by 0.3%; one worker's memory
without the output is 11.2 MB for 7.9 on Wikidata four times (figures of the check, before the repair).

## Model prices

In thousands of model cycles for both blocks of a pair, from `../sim` with the marks of `../shipped`. **They are not measurements.**

| | Wikidata 73+75, stock | J | h06 18+19, stock | J |
|---|---|---|---|---|
| Huffman | 1,281 | 567 | 2,479 | 1,151 |
| front | 1,539 | 811 | 2,782 | 1,602 |
| both | 2,820 | 1,378 | 5,261 | 2,753 |
| constructor | 3,302 | 3,305 | - | - |
| finish | 1,506 | 1,501 | - | - |
| all | 7,629 | 6,183 | - | - |
| instructions, Huffman and front | 7,782 | 4,104 | 14,708 | 7,658 |

The forecast for 73+75 was 1,400 (1,370 to 1,490). For h06 it was a mean of 1,290 a block over all blocks; this pair has 1,376 and saves 1,254 a block
(forecast 1,050 to 1,300). These are pairs in a warm process. A process's first pair saves less: 1,470 for Wikidata's 69+71 and 1,979 for h06's
16+17, against 2,508 for 18+19. The constructor and the finish of the h06 pair ran but were not traced.

## What is open

- Compilers: 1.99.1, and 1.80.0 for the library in both profiles (`tests/oldest.sh`; no tests there, a development dependency wants a newer edition). Only one target
  was at hand: the way without lanes was compiled with the feature `front-ranks` off and with `--cfg miri`, not for Windows, macOS or ARM.
- Assembly bodies were read against their invariants, run against closed pages and under the memory checker, not proved.
- The memory rule: see "The independent check".
