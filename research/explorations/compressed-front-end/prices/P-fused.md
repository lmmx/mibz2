# The fifth candidate: one block at a time, its lookups and its front in one loop. Frozen before it is built (27 December, 07:43 UTC)

`../one-lane` is stopped: by the memory rule, and it was under the line of 600 before that. This is another candidate with its own forecast. It is not a repair of that one, and it is said here that it takes over most of its code. Two things are new.

## 1. The loop (`wave3-verdicts.md`)

16 literals of the dense front's append and 12 lookups by turns, the front one batch of 2,048 symbols behind the lane, in one hand-written loop of 32 slots. Everything else of the front runs between batches as it does now. Left out on purpose: a second ratio, the turn of 64 slots, the prefetch, structure and strips beside the lookups.

- The front starts on what the header says (alphabet, order of the bytes, selectors for the number of symbols) and must come to the present decision when the block has ended. A block refused late, or found bad, drops what the front did; its symbols are all there, and it goes the way it goes now.
- A block for which the queues' buffer must grow goes apart, lane first and front after it, as now. So does a tiny one.

## 2. Memory, bounded for every input and not only for those tried

The last page found that a worker had two readers' tables (118 and 122 kB) and a list that a header could ask 144 kB for. Now:

1. **One reader's tables at a time.** A worker that turns from one reader to the other gives the first one's back before it makes the second's. Tiny blocks go to the lane again (so that Wikidata's do not make it turn 200 times); only blocks of all 256 values, and what the lane leaves, go to the shipped reader.
2. **The list of runs lies at the end of the symbols' own buffer.** A run is 8 bytes and is read before the 50 symbols or more that it stands for are written. With the end mark flush with the buffer's end, the list is never overtaken: before run i the lane has written at most 50 G + 4 bytes, G the groups before it, and at least as many groups are left as runs.
3. **The buffer grows only once the whole header has been read through and is sound.** A refused header costs no more than it costs the shipped reader.
4. The shipped reader keeps its own `reserve(900,100)`, on a buffer that is large enough or empty, so that nothing doubles. `src/block.rs` is not changed any more.

By reading, a worker holds at most **16 kB** more than a shipped one (state 122 for 118, a context, some 6 of strips, a list's end), on any input.

## Forecast

Thousands of cycles saved a full block against shipped, by the same meter and the same sample as the four before:

| | central | range |
|---|---:|---:|
| Wikidata | **755** | 690 to 780 |
| of that, the loop against the same decoder without it | 175 | 140 to 185 |
| of that, the memory's rearrangement | -3 | -8 to +3 |
| h06, held out | **1,260** | 1,170 to 1,310 |
| later stages, each | under +5 | |

What it may be worth, not a result: at 0.0185 ms and with the attack's 150 for the loop, 13.2 ms of 125.77 if all of it arrives, **9.9 with a quarter off**, 6.6 with half.

Memory, one worker: every file at most **+1.5%** (16 kB of 1.16 MB, the least that a shipped decoder takes for a full block); ordinary files as before, on average some 24% less.

## Rules

- **Saved over the sample: under 600 stops it.** The line of `J-join.md`, not moved.
- **The loop itself, against the same tree with the same kernels apart: under 140 on the file's mean block and the loop goes**, and with it the candidate, since the rest is under 600.
- **Memory: above +5% on any input stops it, and it is not repaired.** One worker: every file of every reader so far, valid and damaged, this campaign's, the ordinary ones, and those of a new reader. 2, 4 and 10 workers: where the medians of 31 runs taken in turn are above +5%, the highest run decides, against the highest of as many shipped ones:
  the number of workers that find a block in a small file changes from run to run in both programs, and with it the median. Both figures are given.
- No later stage dearer by more than 15.
- Bytes and errors as shipped on everything; planted faults for each new condition (the front never reads a symbol that is not written; the list is never overtaken; a bad block leaves nothing behind); guard pages on both sides; Rust 1.80; two copies in one program; frame pointers.
- An independent review of the finished patch before any proposal. **No i9 run without Louis.**
- One build. If a rule stops it, the reason is written here and there is no sixth form of it.

---

# Verdict (27 December, 13:08 UTC): stopped by the memory rule

Everything above this line is as it was frozen. The build is `../fused`, tree `1fa05e28`.

| rule | result | |
|---|---|---|
| saved over the sample, 600 | **748** (median pair 676, range 597 to 1,214) | holds |
| the loop at the file's mean block, 140 | **160** | holds |
| no later stage above +15 | +7.1 (wiring: the same code in another place) | holds; the forecast's +5 is missed |
| memory above +5% on any input | **+7.25% at one worker; +6.65 / +6.50% at two (median / highest of 31 runs in turn); +6.36 / +6.18% at four; +5.69 / +6.35% at ten. Shipped against itself on the same files: 0.00 to 0.16%** | **fires** |

Found by the independent reader of the frozen tree, made again here with the campaign's own program. `../fused/results/review/memory` has the file for one worker and the programs that made them all.

**The files.** Valid, taken by the pool, accepted by `bzip2 -t`, and not what any encoder writes: joined streams, first a level 9 block of 824,310 rows with few symbols whose header claims all 18,002 selectors, then a level 3 block of 30 rows with a header padded past 65,536 bits.

**The cause.** `Dense::has_room` asks whether the queues' buffer is large enough, and that buffer also serves the shipped records path, which leaves it as long as its last block. So behind such a level 9 block a front of level 1 to 3 is begun beside the lane, and makes its list of strips (218 kB at level 3). Shipped makes no such list for this block, since its front declines it.
A worker then holds up to 222 kB more, not the 16 kB that this page promised "on any input". The bound took for granted that shipped has a list of strips wherever we make one. The 666 files that the figure of +3.4% rests on had no such order of blocks.

**What it does not touch.** What encoders write: plain bzip2 files joined by `cat` come to +0.02% at most from this cause; on average over the 666 files the peak is 6% lower than shipped's.

**What would close it.** The reader tried it in a copy: begin a front beside the lane only where the list of strips is already large enough, and have the front that comes after the lane decline first. The same files then give +0.14%, and a search over 3,744 made files stays under +3.4%. That copy was not priced, not reviewed and is not in this repository.

**This page said: one build, no repair, no sixth form.** So nothing of the kind is built. Whether it may be is not for this campaign to decide after the result. It is put to Louis.

**What else the review of the frozen tree said** (`../fused/results/review/readers.json`; four readers and one who tried to refute them; ended 14:14 UTC):

- Memory safety: no fault and no difference, over some 163,500 plans between closed pages, 570,000 tables each alone between them, memcheck, eight planted panics. Three small things for whoever takes the code: a branch in `Lane::go` that nothing reaches any more, no test of a buffer of the shipped reader's (900,100 bytes) under a claim of 18,002 selectors (900,119), and two comments that still send a refused block to the shipped reader.
- Prices: the figures reproduce from their rows; what the model leaves out moves them by tens of thousands either way. The reader's own figure for the file's mean block is **700 thousand (610 to 790)**: 13.0 ms if all of it arrives, 9.7 with a quarter off. The mean hides that most blocks save about 650: three pairs of dense blocks lift it.
- This campaign's own checks of the frozen tree ended without a difference: `../fused/results/{exact,closed-pages,rest,faults,memory-1,memory-n,memory-outliers}.txt`. 63 of 64 lines of the planted faults as wanted at first; the one that no test noticed changes nothing (`faults.txt`).
- Same answers: no difference in bytes, errors or places over 14,200 generated streams at 1 to 10 workers, 878,135 generated candidates block by block (437,172 read by both readers, 53,424 fronts), the corpora and the made files; no sound block refused; no panic. (Damaged copies of the large corpora: this campaign's own runs.)
- The one who tried to refute the findings made the memory one again with files of their own (+7.16%), and found level 3 alone above the line: level 2 gives +4.9%, level 1 +2.6%.
- Two costs that no rule covers and no encoder's file has: small blocks for the two readers by turns, each far from the next candidate, take 1.53 times shipped's instructions (new tables at each turn); and small blocks that claim more selectors than they have bits for, with code lengths padded by hundreds of thousands of steps, 1.93 times (the header is read twice). Both had been called mended in `Q-fused-build.md`, section 1; they are for the forms that were known then, and not for these.

**If a successor is allowed**, this is all that would change in it, and nothing of it is built: a front is begun beside the lane only where the list of strips is already as large as it wants; the front after the lane declines before it makes that list; the branch in `Lane::go` goes; the comments are put right; tests for a claim of 18,002 selectors in the shipped reader's buffer, and for what a worker holds over random orders of blocks of mixed levels against what the shipped one holds. The two costs above would be looked at, and mended only if that takes nothing from the rest. By reading, no Wikidata block loses its place beside the lane by it: each worker's first front of a level goes apart already, and makes the list.
