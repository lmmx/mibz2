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
- while fewer than E second blocks are claimed and not yet written,
- while the second block is inside the window, 4 blocks a worker from the first unfinished one, or among the next E beyond it, and
- if nothing else lies between: a large block with all 256 byte values, or a second tiny one, ends the claim. That is work for the others.

It reads the Huffman symbols of both full blocks in one loop. Then it plans the claimed blocks in order: the first block's
front and constructor, any tiny blocks, the last one's. It publishes each as soon as it is planned.

**Nobody waits for a waiting worker.** A worker asks the pool for work only when everything it claimed is published, also while
some block has no room in the output (`need`). So each candidate before `next` is planned or in the hands of a running worker, the
first in the queue always gets there, and an epoch that did not fail ends without a gap. A claim is given up early only once the
attempt has failed. The order of publication does not matter: plans and buffers lie at their block's index, and only the first
unfinished block is given its place in the output. A panic, or a block that cannot be planned, cancels the pool as before.

**The budget E** (`claim.rs`, `extra`) is how many blocks more a decoder may have in hand than shipped would: 5% of what the file takes in any case (its full blocks times what one has written on average so far, and 0.6 MB a worker for each level) in units of 0.25 MB for each level.
Wikidata four times at ten workers has 19, Wikidata 5, h06 3, and a file with under 45 blocks has none at one worker. Until a block has been planned E is 0, so the first claims are of one block. With one lane E is 0 and the order of work is shipped's.
In the crate's own tests and under `--cfg join_pairs` E is a whole window, or no small file would ever be paired; the checks are run both ways.

**The window.** Where a writer flushes, a tiny block follows most full ones. 40 candidates are then 20 full blocks, one pair a
worker, and in a simulation of the pool's order (`tests/order.py`) workers waited where they do not today. So up to E blocks are claimed from beyond it, and there a tiny block right
behind a full one does not count. Its buffers are kept apart from the full blocks', or they would all grow to
a full block's size, and its bytes are put into a buffer of about their size. **Few bits can hold many bytes**,
so nothing is claimed from beyond the window while the tiny blocks that wait hold more than 256 KiB a worker together. On Wikidata and h06 they
hold under 2 KB a worker and the bound is never met.

**A second buffer for symbols** comes from a common stock with the claim and goes back when the pair is planned, so there are at most E of them.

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

**This section is of the first frozen candidate, before the repair**, except where it says otherwise; for the trees as they are now see "The independent check".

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

**Own tests**: 24 since the check, all pass. `tests/faults.py` plants 21 faults: 20 fail the test that is meant for them and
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

**Memory before the repair**, most bytes allocated at once beside the input, five runs each (one worker: one run), stock against J:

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

## The third candidate: one lane goes on, two lanes are stopped

Its reasons, forecasts and memory figures: `../prices/N-memory-forecast.md`. **Its checks, prices and independent reading are running; until they are here, nothing below speaks for these trees.**

| tree | digest | |
|---|---|---|
| `j1` | `0bc288f004e6…` | one lane; `patches/j1.patch` |
| `j` | `4bcf255a55cd…` | two lanes with a budget, stopped by the memory rule; `patches/j.patch` |
| `jb`, `jl` | `3a2f4f469b63…`, `0a34c6425059…` | `j` on b2v9, `j` on LB64 |

## The independent check

Four parts attacked the first frozen candidate (`e9e3449fb32b…`; its patches are kept in `patches/rc1`): unsafe code, malformed input, prices, and the other branch's changes on top. No wrong output, wrong error, memory fault, hang
or deadlock was found. Everything below was seen again on the frozen trees, or in their source where it says "by reading", before it was mended. **The figures here are counts and model prices. None is a time.**

The trees after that repair, the second candidate:

| tree | digest | |
|---|---|---|
| `j` | `d2d9c1122e59…` | two lanes; `patches/rc2/j.patch` |
| `j1` | `a7224439067d…` | one lane; `patches/rc2/j1.patch` |
| `jb`, `jl` | `a00b00d48272…`, `475e7ab314f2…` | `j` on b2v9, `j` on LB64 |

### Found and mended

| finding | seen again | mended | test that fails without it |
|---|---|---|---|
| Two versions of the crate in one program do not build with `lto = "fat"`; one version from two sources does not link with any | 4 of 6 programs fail on the frozen tree, none on stock | names and labels of the loops come from a static of the build | `tests/two_copies.py` |
| Does not build on Rust 1.80, where shipped does | 16 errors | `avx` named beside `avx2` (17 lines, in the sources before this repair began); with and without it 1.99 gives the same machine code | `tests/oldest.sh`, both profiles |
| A claim passes over whatever lies between two full blocks: 30 large blocks for one worker while the others wait, in a model of the order 1.9 times shipped and more | 30 in each claim on a file made for it | a claim ends at the first block that is neither full nor the free tiny one: three blocks at most. Wikidata loses one pair of 117 | `a_claim_ends_at_a_block_for_others`, `a_file_with_blocks_for_others_between_the_pairs`; `tests/order.py --check` |
| Tiny blocks that hold much go uncounted: 47% more memory on a file made for it | yes, 304 MB for 207 | past 256 KiB a worker held by those that wait, every block counts | `the_window_counts_…`, `tiny_blocks_that_wait_count_by_what_they_hold`; `tests/memory.py` |
| A tiny block could keep the room of the largest | 0.9 MB for a block of 23 bytes | its bytes go into a buffer of their size | the same test |
| The shipped reader had a symbol buffer of its own beside the lanes' two | by the allocator's own list | one pool of buffers | `a_pair_whose_blocks_go_different_ways` counts them |
| Assembly reads a pair `(u32, u32)` in an order that Rust does not promise | by reading | an assertion at compile time | itself |
| `Lane::new` and `run` were safe in name only | by reading | `unsafe fn`, with what a caller owes | - |
| The made files proved less than they said: the deepest table and the tightest refills never reached a lane | 0 of 5 such blocks read by one | forms with 255 byte values; blocks about row 65,536 and of 65,535 to 65,537 rows that the dense front takes; the census is printed and each made block must have gone its way; public lines are counted apart | `tests/made_files.py --census` |
| `tests/order.py` had old costs and two kinds of block | yes | the metered costs, four kinds, and the buffers that are out | - |
| Wrong here: "at most 0.5%" more memory on made files; 240,792 bytes a room; that nothing is lost at level 1 | yes | corrected above | - |

The model of all interleavings of the pool (up to 6 blocks, 1 to 3 workers, every kind of block, any failure) was run again on the new `claim.rs`, with tiny blocks counted and not counted at every step where one waits: 365 million states, no deadlock, no gap, no lost buffer.

### Memory: the frozen rule still fires

The rule: stop and report if J's peak is more than 5% above shipped **on any input**. `tests/memory.py`, seven runs (one at one worker), medians of the most bytes at once beside the input, against shipped. J before the repair in brackets.

| file | J, 1 worker | 4 | 10 | J1, 1 worker | 4 | 10 |
|---|---:|---:|---:|---:|---:|---:|
| base64 text | **+6.2%** (6.2) | **+11.0%** (9.7) | **+10.9%** (10.1) | +0.7% | +0.3% | +3.1% |
| random bytes but one value | **+8.7%** (11.1) | **+13.8%** (15.0) | **+8.1%** (9.0) | +3.2% | +3.1% | +2.0% |
| the same, every second block with all 256 | +2.9% (10.1) | +4.1% (14.6) | +4.7% (7.3) | +2.9% | +3.8% | +5.0% |
| made: tiny blocks of 900,000 rows | **+7.3%** (7.3) | **+5.1%** (38.2) | +2.3% (46.9) | -0.8% | -1.9% | -2.4% |
| made: the same behind blocks of 60 letters | +3.7% (3.7) | -5.6% (18.2) | -6.5% (25.9) | -0.7% | -1.4% | -3.6% |
| made: 44 small full blocks and 44 tiny ones behind a slow one | +3.7% (3.7) | **+17.3%** (17.2) | **+24.6%** (20.0) | -4.6% | -9.7% | -14.2% |
| Wikidata | +0.3% | -2.3% | -4.3% | -0.2% | -0.7% | -1.5% |
| Wikidata four times | +0.1% | -0.5% | -1.8% | -0.1% | -0.3% | -0.5% |
| h06 | 0.0% | +0.2% | -0.1% | -0.3% | -1.5% | -1.5% |
| text | +2.8% | +4.0% | +2.5% | -0.4% | +0.2% | -0.2% |
| `cargo` | +1.8% | -0.8% | -2.0% | +0.3% | -1.4% | -2.6% |
| `librustc_driver` | +1.5% | -0.5% | +0.5% | +0.1% | -1.1% | +1.3% |
| records, random | 0.0% | +0.1%, +0.7% | 0.0%, -0.7% | 0.0% | -0.8%, 0.0% | -0.1%, +0.1% |

- **J is above 5% on text that hardly compresses, and on made files.** J1 is not on the files of this table (5.0% once, as a median; single runs of both lie further apart). **On others it is**: see "The last reader" below. This line first said "on any file here", and other pages took it for a rule that J1 keeps. It does not keep it.
- What the bytes are, on base64 text: the second block's symbols (0.7 MB a worker), the second room of tables (0.2 MB), and one finished block more a worker that waits. All three belong to reading two blocks at once. The third symbol buffer was the only one that cost nothing to give up.
- On the last made file nothing holds much: 13 to 46 MB in all. Twice as many blocks wait there, because tiny ones do not count.
- **A way to meet the rule on ordinary files, tried and not built in**: never pair a block of 4 million bits or more. Medians of three runs were then +0.7, +1.5 and -0.5% on base64 and +3.2, +0.3 and +1.9% on random bytes but one value. No block of the corpora but `random` is so long (the
  longest for a lane has 1.6 million), so it changes none of their prices. Where it applies it gives up the second lane, some 1,300 k model cycles a block of `random`. That is past the 5 k allowed for this repair, so it is a decision and not a repair.
- Text at ten workers, memory held by the process (five runs, medians): 143.5 MB shipped, 154.1 J, 145.1 J1. **The proposed run counts a peak above 1.05 as a loss.** One worker on Wikidata four times, without the output: 7.9 MB shipped, 8.6 J (11.2 before), 7.4 J1.

### Price of the repair

Model, thousands of cycles a full block, the pair before as warm-up. The instructions are the same to the last hundred in every pair.

| | shipped | J frozen | J repaired | | | shipped | J1 frozen | J1 repaired |
|---|---:|---:|---:|---|---|---:|---:|---:|
| Wikidata 11+12 | 3,672.9 | 3,037.1 | 3,038.2 | | Wikidata 11+12 | 3,672.9 | 3,163.2 | 3,162.8 |
| 65+67 | 3,863.2 | 3,170.3 | 3,169.9 | | 65+67 | 3,863.2 | 3,315.1 | 3,317.4 |
| 97+99 | 3,949.5 | 3,223.2 | 3,222.8 | | 221+223 | 3,656.5 | 3,147.8 | 3,146.3 |
| 221+223 | 3,656.5 | 3,016.0 | 3,015.2 | | h06 18+19 | 6,674.0 | 5,689.3 | 5,700.4 |
| 371+373 | 3,767.2 | 3,127.4 | 3,129.7 | | | | | |
| h06 18+19 | 6,674.0 | 5,431.6 | 5,433.8 | | | | | |
| 67+68 | 6,502.1 | 5,284.6 | 5,284.4 | | | | | |
| 110+111 | 6,588.8 | 5,342.0 | 5,342.1 | | | | | |

The frozen J run twice differs by 1.1. J1's 11 on h06 are a few mispredicts more in every stage with not one instruction changed: how the code lies. The tiny blocks are not in the model's pairs. Counted instead, over Wikidata's
last quarter with its tiny blocks: 485.7 million instructions before and 485.4 now, the weighted count `U` 196.2 and 196.0 million (J1: 199.6 both times). So the repair costs nothing that either meter sees.

### Prices, checked and worked out again from `results/`

| said | now |
|---|---|
| LB64 and the join do not disturb each other | the frozen test fails by a hair on Wikidata: -10.01 of 10, its constructor alone -11.7 (h06 -11.6). With three pairs of warm-up it is +12.6 and +5.0: the third set of the constructor's buffers was still growing in the measured pair. Seen again here on two pairs: LB64's constructor on the join 899 and 791 with one pair, 883 and 772 with three; without the join 889 and 771, 884 and 775. b2v9: +3.5, holds |
| LB64 on top loses 32 on h06 and gains 7 to 10 on Wikidata | warmed: loses 6, gains 20 |
| (missing) the sample without blocks priced earlier | J 653, J1 519 (7 pairs left); 676 and 538 (4 pairs) |
| (missing) J1 against the line of 600 | 584: under it, see `i9/README.md` |
| (missing) ten workers and one third level | about twice as many full blocks wait to be written: 32 for 16 on Wikidata four times (`tests/order.py`). Lines read from memory a full block of Wikidata, ten real threads and 20 MiB (Cachegrind, one run each here): 3,589 shipped, 4,586 J before the repair, 5,102 now, 3,868 J1 now; the check had 3,595, 5,513 and 3,266 (medians of 3). It is in no price above, and may take most of what the second lane earns: `i9/README.md` |
| the i9 plan has one warm-up too | that is a whole call before the rounds, not a pair of blocks; it stays |

### What was run on the trees above

All against the shipped tree built the same way. Nothing differs in any row.

| what | `j` | `j1` | `jb` | `jl` |
|---|---|---|---|---|
| unit tests of `joined` and `claim`, with the overflow checks | 24 pass | 24 | 24 | 24 |
| planted faults (`tests/faults.py`) | 21 of 21 seen | - | - | - |
| whole files at 1, 2, 3, 4 and 10 workers: the corpora, mixed levels, small ones, Wikidata twice and four times, those of the memory table | 640 cases | 640 | 640 | 640 |
| damaged files | 3,000 | 3,000 | 3,000 | 3,000 |
| made blocks (25 of 35 sound) in 211 files | 1,688 lines; by the direct route 568 with bytes and no fallback, 276 errors | the same | the same | the same |
| two copies in one program, three kinds of link-time optimisation | 6 of 6 build and decode | 6 of 6 | - | - |
| Rust 1.80, library, dev and release | builds | builds | builds | **does not: LB64's own code** |
| dev with and without frame pointers; release with them; by size with thin and by speed with fat optimisation; with assertions | 6 builds | 6 | 2 | 2 |

The whole files, damaged files and made blocks ran on programs built before the last change, which touched one comment and one test: rebuilt from the trees above, the machine code of all four is the same.

LB64 alone on the shipped tree fails on 1.80 with the same 41 errors, all in files of its own (`sq_moment.rs`, `settled.rs`, `settled/fold.rs`, `settled/group.rs`): `target_feature` on functions that are not `unsafe`. That is for its own branch.

### The last reader

Somebody who had seen none of the reports read the repaired trees and ran files of their own on them: 4,000 made and damaged ones against a decoder of their own, 31 programs and texts of this machine, memcheck, two copies in one program, builds with the i9 plan's alignment flags. **No wrong output, wrong error, panic or memory fault; no fault in the
assembly or the pool by reading.** And four things that keep the join from a proposal as it lies:

1. **One lane breaks the frozen memory rule too** (`../prices/M-memory.md`): `openssl` at level 1 +6.4% at one worker. The papers said that it does not. Two lanes: seven programs at level 1 +5.8 to +11.6%, 3 MB of source text at level 9 +12.3%.
2. One lane is under the line of 600 (585). Known.
3. The i9 plan said that its alignment flags do not reach the loops. They do. Corrected, and both builds with them were checked by the reader on 31 files and 500 made cases.
4. The figures for a shared third level are the first candidate's; on the repaired one, Wikidata, one run: 5,102 lines read from memory a block for two lanes, 3,868 for one, 3,589 shipped. To be counted again on x4.

So the candidate changes once more, in what it holds and not in how it decodes: `../prices/N-memory-forecast.md`.

### Not done, and why

- **Notes that need no change**: the exact bounds of the lanes (each now has a test aimed at it, `../lanes/README.md`); the two registers fewer in builds with frame pointers (said beside `strips`, and such builds are among the checks); a header full of steps that lead nowhere is read twice (228 million instructions for
  93 on 1 MiB of them; it grows with the input and stops where shipped stops).
- **Small leftovers**: five names of assembler variables in the symbol table, the lanes in plain `.text`, no unwind note for the one inner call of `append`. Nothing can panic there.
- **Blocks with all 256 values** still go the shipped way, so the lanes' code for symbol 256 runs in tests only.
- **Not checked**: other processors, Windows, macOS, ARM; the crate's whole test suite on these trees; the made files' memory at more than ten workers; anything by a clock.
