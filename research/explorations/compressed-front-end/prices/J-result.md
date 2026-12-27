# The joined front end: what was measured of it, against what was frozen

Not final: the independent check's four parts have reported (their corrections are in, marked **[audit]**), the repair is being made, and everything is measured again after it. Model prices and counts, of one worker unless said. **No figure here is a time, and none is a physical result.**

Candidate: `join/patches/j.patch` (J1: `j1.patch`). Measured on the tree `da16b3029c04...`, which is the frozen one (`e9e3449fb32b...`) but for one statement that does nothing. Frozen beforehand: `J-join.md`, `J-protocol.md`. Corrections made
before this result: `J-reconciliation.md`. Meter: `join/meter`.

## Model, thousands of cycles a full block

| | Wikidata, shipped | join | saved | h06 (held out), shipped | join | saved |
|---|---:|---:|---:|---:|---:|---:|
| Huffman | 706.8 | 319.9 | 386.8 | 1,192.5 | 545.9 | 646.6 |
| front | 800.7 | 444.0 | 356.7 | 1,362.6 | 786.6 | 576.0 |
| constructor | 833.5 | 835.4 | -1.8 | 971.3 | 973.8 | -2.5 |
| wiring | 232.7 | 233.0 | -0.3 | 371.4 | 372.6 | -1.2 |
| edit | 62.9 | 63.3 | -0.4 | 79.8 | 80.0 | -0.2 |
| walk | 609.1 | 611.2 | -2.1 | 1,267.1 | 1,270.3 | -3.2 |
| finish | 824.7 | 826.5 | -1.7 | 1,221.4 | 1,222.3 | -0.9 |
| pool | 0.6 | 1.3 | -0.7 | 0.6 | 1.4 | -0.8 |
| **all** | **4,071.0** | **3,334.6** | **736.5** | **6,466.8** | **5,252.9** | **1,213.9** |
| frozen forecast | | | 738 (660-755) | | | 1,205 (1,050-1,300) |

One lane, nothing paired (J1): **584.1** saved on Wikidata (479 to 908) and **941.1** on h06. So the second lane and the pairing earn 152 and 273, all of it in the Huffman stage (476.4 to 319.9); they cost 1.1 more second-level misses a block (thousands) and
nothing later that the meter can see. J1's Huffman stage is 476 where `J-join.md` guessed "430 and not 292" for its loop: that was the loop alone, this is the stage with headers and tables.

All 32 pairs are cheaper: 604 to 1,155 a block on Wikidata, 966 to 1,267 on h06.

| frozen rule | figure | |
|---|---|---|
| stop below 600 saved over the sample | 736 | holds |
| stop if a later stage is dearer by more than 15 | 2.1 (h06: 3.2) | holds |
| h06 outside 1,050-1,300 weakens the Wikidata forecast | 1,214 | inside |
| stop if peak memory is 5% above shipped **on any input** | -0.7%, 0.0%, -1.2% (Wikidata, x4, h06; ten workers) | holds on these |
| the same, other inputs [audit] | base64 text +10% at 4 workers, +5 to +6% at 10; random bytes without one value +14% and +9%; a file made for it +47% | **fired**. First given here as "holds": the rule says any input, and only the three files had been looked at |
| the interaction with b2v9 is under 10, in all and by stage | +3.5 (h06: +9.3); largest stage 7.4 | holds |
| the same with LB64 | -10.01 (h06: -6.0); the constructor alone -11.7 and -11.6 | **does not hold** [audit]: first given here as "-9.9, holds", which was rounding and left the stages out. In counts it holds. A forecast with a limit, not a stop rule. With a longer warm-up the constructor's part goes away and the sign turns; see below |
| **J1** by the line of 600 | 584 (h06: 941) | **under it** [audit]. The line was written for the join of two lanes and is not moved for this. J1 is one lane: 476 of Huffman for 320. It is in the proposal as the smaller change to compare with |
| the sample without the blocks priced while the kernels were made | J 653, J1 519 (7 pairs left); without every list that could be found J 676, J1 538 (4 pairs) | reported as asked; it was missing [audit]. The pairs left are smaller blocks; the fit by size gives 713-720 for the file with or without them |

## Counts, whole files (Callgrind; U = Ir/4 + 14 a mispredict + D1 misses + 4 a 256 KiB miss + 8 an I1 miss)

| ratio to shipped | instructions | mispredicts | D1 misses | 256 KiB misses | 2 MiB misses | U |
|---|---:|---:|---:|---:|---:|---:|
| Wikidata, as counted | 0.790 | 0.847 | 1.011 | 0.971 | 1.023 | 0.832 |
| Wikidata, the walk taken as unchanged | 0.810 | 0.847 | 1.026 | 1.008 | 1.013 | **0.849** |

**The walk's 46 million fewer instructions are not work.** They are one instruction a byte of buffers zeroed again (`out.resize(n, 0)` in `src/open.rs`, a `rep stosb` that Callgrind counts byte by byte): full blocks no longer get a buffer
that a tiny block had cut short. The model, which prices such a fill as a fill, has the walk 2 k dearer. So the second line is the one to quote.

Guards, U to shipped: text 0.949 and 0.953; `cargo` 1.000 and 0.966; `librustc_driver` 1.000 and 0.881; runs 0.986; pattern 1.000; records 1.001; random 1.000; onebyte 1.003 (0.08 million in all). None loses anything that a clock could see.
Text and binaries gain only what the shipped and the dense front take of them; most of their blocks still go the shipped way.
On text and runs the join's constructor and finish run 3.8% and 1% more instructions with not one more write, miss or mispredict, and with b2v9 on top exactly twice that fewer: a loop that nobody changed, compiled with an instruction more or
less. Some 41 k instructions a block on text; it is in the figures above.

## Memory (counting allocator, MB of 1e6, medians of five runs; one worker, two)

| peak live, the contiguous attempt | 1 worker, shipped | join | 4, shipped | join | 10, shipped | join |
|---|---:|---:|---:|---:|---:|---:|
| Wikidata | 456.8 | 456.8 | 473.9 | 473.8 | 504.0 | 500.5 |
| Wikidata x4 | 1,807.7 | 1,807.7 | 1,826.1 | 1,826.0 | 1,859.8 | 1,859.2 |
| h06 | 271.2 | 271.0 | 286.9 | 286.5 | 315.9 | 311.9 |

The destination is most of it. Without pieces of 32 MiB and more the workers hold 95.3 for 89.6 on Wikidata and 119.1 for 107.2 on x4 at ten workers: +6% and +11%, about 0.6 and 1.2 MB a worker. The rule is about the peak, and holds; the
working memory is given so that nobody is surprised by it. The join's builder measured other files with another program (`join/README.md`): medians up to +3.6% (text), and single runs further apart than 5% on text and `cargo`, where the
shipped decoder's own runs are 7% apart.

**[audit]** On text at ten workers the memory held by the process grows by 7.3% (142.5 to 153.0 MB; J1 by 0.3%), while its peak live bytes grow by 0.3%. One worker's working memory on x4 is 11.2 for 7.9.

## Ten workers and one third level [audit]: a cost that is in no figure above

The model has one worker and no shared cache. Counted with ten real threads and one last level of 20 MiB (Cachegrind), lines read from memory a full block:

| | shipped | one lane | two lanes |
|---|---:|---:|---:|
| Wikidata (medians of 3) | 3,595 | 3,266 | **5,513** |
| x4 (means of 2) | 3,773 | 3,528 | **5,122** |

Writes go the other way, by 1,500 to 1,800 a block. **A pair's first block often waits for others before it can be written out, so twice as many finished buffers are out at once (35 for 17), and their pages have left the cache when they are read.** At 100 cycles more
for such a line that is 26 a block on x4, at 250 it is 87. What is left of the join is then 685 or 624 (for 711), and of what pairing earns over one lane 112 or 37 (for 149).

| whole call, x4, ten workers, three quarters carried | j / stock | j1 / stock | j / j1 |
|---|---:|---:|---:|
| no third level (as frozen) | 0.922 | 0.937 | 0.983 |
| memory 100 dearer | 0.924 | | 0.987 |
| memory 250 dearer | 0.931 | 0.935 | 0.996 |

The frozen forecast stays 0.921 and 0.983. **The run may well not tell two lanes from one**; by the proposal's rule one lane then goes on. An order of work meant to answer this was built and stopped by its own rule: it takes away 28% of the extra lines (`A-apart.md`).

## Malformed input, fallback and the pool [audit]

- **Bytes and errors as shipped in every case**: 32,500 generated files at 1 to 32 workers, limits, small files by hand, headers of 63 and 66 MiB, damaged copies of the corpora. The way taken (direct or fallback) was the same each time too.
- **No deadlock, hole or lost buffer** in all interleavings of up to 6 blocks and 3 workers (365 million states), nor with a panic at each of 31 places in the real code (8,653 stops), nor with random pauses.
- **A claim can be far too long.** It passes over whatever lies between two full blocks, large blocks with all 256 byte values too: up to 40 blocks for one worker while the others wait. In a model of the order that is 2.1 to 2.8 times the shipped time on files made of one full block
  and 14 to 30 of those by turns. No corpus has it (the longest claim is 4 on Wikidata, 2 on the binaries). To be mended: `join/REVIEW.md`, decided before the repair.
- The made files prove less than they said: the deepest table and the tightest refills have all 256 byte values, which no lane reads. The kernels' own tests do reach both. To be mended.

## Unsafe code and assembly [audit]

- **No memory fault, wrong output or hang**: every line read; closed pages on both sides of every allocation (1.6 million lane readings, 260,000 code sets, 128,000 dense blocks), canaries between fields, Memcheck. 12 builds, frame pointers and assertions among them. No instruction beyond what is asked of the processor.
  Of the faults planted, all that can do harm are seen. The refill bound is exact and has no spare: a general generator misses it in 93,749 readings, one aimed at it does not.
- **Must be mended: two copies of the crate in one program.** Two *different* versions do not build with `lto = "fat"` (the loops' labels are fixed names), and the same version from two sources does not link at all. The shipped crate does both. A cure of some 20 lines takes the names from a static of the build; tried on the real crate.
- To be tidied: two functions that are safe in name only; one layout of a pair that Rust does not promise.
- **Must be mended: the frozen candidate does not build on Rust 1.80**, the crate's oldest compiler, and shipped does. Reading and lint had found nothing; a 1.80.0 toolchain said it at once (found after the four reports). `avx` has to be named beside `avx2`; done in the sources, the machine code on 1.99 is the same.
- Not checked: Miri on the lanes (it cannot run them), processors other than this one.

## With the strip constructor (b2v9) and the page speller (LB64) of the other branch

Each pair of changes was built and priced as one decoder. Savings a full block against shipped, thousands of model cycles:

| | alone | on the join | both together | interaction, model | interaction, counts (instructions) |
|---|---:|---:|---:|---:|---:|
| b2v9, Wikidata | 126.0 | 129.5 | **865.9** | +3.5 | +1.3 |
| b2v9, h06 | 109.9 | 119.1 | **1,333.0** | +9.2 | +0.5 |
| LB64 (on b2v9), Wikidata | 146.4 | 136.5 | **872.9** | -9.9 | -0.6 |
| LB64 (on b2v9), h06 | 93.1 | 87.0 | **1,300.9** | -6.1 | -0.1 |

- The join and b2v9 do not stand in each other's way: what the constructor reads twice is still there in the form it wants, and its saving arrives whole.
- **Exact** [audit]: both joined versions with the other branch's changes gave stock's bytes and errors on whole files, 4,000 damaged copies, made files, forced refusals of the constructor and builds with assertions. Everything that b2v9 and LB64 read of the front
  is as the shipped front leaves it (18 properties, compared after each of some 2,400 blocks). One thing differs and nothing rests on it: the dense front uses 1 to 7 more chunks. At level 1 a block that needs 302 chunks of 304 may lose the constructor that little earlier; the bytes are the same.
- **LB64's constructor is not dearer on the join** [audit]. The join keeps two plans waiting, so three sets of the constructor's buffers go round, not two; with one pair to warm up, the measured pair paid for growing the third. A worker pays that a few times a file, not once a block.
- With three pairs to warm up (8 Wikidata pairs, 6 of h06), the same six arms: the join's own saving does not move (822 to 819; 1,240 to 1,244). Interactions: b2v9 +8.1 (Wikidata) and +3.5 (h06), LB64 **+12.6** and +2.7, for -10.2 and -5.4 on the same pairs before.
  So the frozen test for LB64 on Wikidata fails by a little on either side of nothing, and which side depends on the warm-up. None of it is a gain to count on: one arm against itself differs by 4.
- LB64 on top of the join and b2v9, warmed so: **20 less on Wikidata, 6 more on h06**, for "7 less" and "32 more", which this page first said and takes back. That h06 loses is within what the meter can tell from nothing.

**For the i9** [audit]: the join and shipped decide whether it is worth having; one lane answers another question, whether the second lane pays, and costs the second batch. b2v9 and LB64 wait for a run of their own; if b2v9 goes first, the arms are made again on it.

## In milliseconds, by the rule of 0.0185 a thousand cycles a block (still a model)

Sample to file: the sample's blocks are 3% larger; the file's saving is 717 (`J-reconciliation.md`). 717 is 13.3 ms; less the file's end, where nothing is paired, 13.2; **9.9 with a quarter off**; 6.6 with half off. The whole call was 125.77.
