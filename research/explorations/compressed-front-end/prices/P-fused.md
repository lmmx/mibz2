# The fifth candidate: one block at a time, its lookups and its front in one loop. Frozen before it is built (27 December, 08:10 UTC)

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
