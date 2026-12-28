# Handoff, 28 December 2026

All costs here are **model prices** or counts. Nothing has been timed on the i9, and no figure is a claim about it. This campaign starts no new work; it stays reachable for questions.

## 1. Wikidata, sixth candidate: made elsewhere

Louis allowed a successor to `fused/` on 28 December and gave it to another session, from commit 71dd4526d. **Nobody builds, prices or reviews it here.** It should have a branch of its own; this branch has nothing more to come.

| what it needs | where |
|---|---|
| the frozen fifth tree (digest `1fa05e28`), how to lay it out | `fused/README.md`, `fused/make.py`, `fused/patches/` |
| why it was stopped, and the full list of what a successor changes | `prices/P-fused.md`, end |
| the fault: a front begun beside the lane makes a list of strips (up to 218 kB) that shipped never makes; +7.25% at one worker | `fused/results/review/memory/plus-7.25-one-worker.bz2`; the same made independently, `fused/results/review/sceptic/made/best1.bz2.xz` |
| what the review found, in full | `fused/results/review/readers.json` |
| test for a claim of 18,002 selectors in the shipped reader's buffer | `review_handoff` in `fused/results/review/safety/rev_tests.rs`; `sceptic/made/handoff*.bz2.xz` |
| two costs that no rule covers (1.53 and 1.93 times shipped's instructions on made files) | `sceptic/made/{turns,pads-same}.bz2.xz` |
| prices by one harness, planted faults, memory by one and several workers | `join/meter`, `fused/tests/faults.py`, `fused/memory/`; procedure for several workers: `prices/Q-fused-build.md`, section 2 |

The fifth's figures, to compare with: 748 thousand cycles saved a full Wikidata block over the sample, 721 to 730 at the file's mean block (13.3 ms of the wall if all of it arrives, about 10 with a quarter off), 1,259 on held-out h06; the loop alone 160 against a line of 140.
Its reader's own central figure is 700 (610 to 790). The forecast for a sixth must be frozen before it is built. `fused/i9/` is a withdrawn draft: never frozen, registered or run.

One lesson from section 2 for it: **at several workers the memory rule can fire without any larger buffer**, because a faster decoder brings another worker to a block that wants a table. The fifth passed at 2 to 10 workers apart from the list of strips, but it was not attacked with files made for that.

## 2. Text and binaries as one patch: `ordinary-candidate/`

**Final state from here, 18:00 UTC. A working research patch, exact in every comparison. It is not frozen as a candidate, its last form has had no independent reader, and it is not declared to have passed the memory rule.**
Tree `b3c9c198`, patch sha256 `3b030e5b`; `ordinary-candidate/make.py TO` lays it out from this repository (checked, the same as the tree that was tested). `README.md` there says what it is, its `results/` hold the runs, and `review/readers.json` what every reader and mender found, in full.

| | |
|---|---|
| price, front to finish | text 11 10,419 to **7,506** thousand cycles (0.72; stop line 7,900), cargo 11 16,224 to **8,732** (0.54; stop line 9,300; just over the forecast 8,700, in its range) |
| same bytes, errors and places | 808 files and 750 made ones at 1, 2, 4 and 10 workers, 3,000 damaged copies, all public ways to decode, closed pages: no difference |
| tests | 391 unit tests and the crate's suite; 110 planted faults, all caught; Rust 1.80, frame pointers, no optimisation, two copies in one program |
| memory, one worker | the pool's attempt at most 104 bytes above shipped on 1,558 files |
| memory, several workers | five files were above +5% by both median and highest in a first series: three in the pool, two by `decode_parallel`. Three were not in any repeat; for `tight-1-both`, shipped against itself shows the same on its twin; `reader-two-b` at 4 was above again in one repeat of four, and 301 runs gave +3.8 / -1.3%. Two refused files at 2 workers by `decode_parallel` stay about +20% in the median, not in the highest |

What whoever takes it up should know:

1. **It has grown past its frozen page.** To hold the memory rule at several workers it now also changes the pool (buffers rest there and change places between workers), the parallel reader (when it asks for a chunk) and the parallel workers (nothing is made behind a refused block). Each round of mending so far opened something that the next reader found, and the last round has not been read by anyone else. That comes first: a review of `src/placed/contiguous.rs`, `src/read.rs`, `src/parallel.rs`, `src/bwt.rs`.
2. **Not measured on the last tree:** Wikidata and h06 by the meter's sample (the rule: not dearer than +15 thousand a block; single blocks before the pool was changed were level), `records`, `random` and the other corpora by count, resident memory, the memory of plans with teams and of the service core, the Python module. The pool's memory series are from before the last edits to the reader and the parallel workers.
3. **Two decisions of Louis's before it can be frozen.** Whether refused files count under the memory rule on `decode_parallel`. And whether the rule at several workers means every schedule: no decoder that is faster in one stage meets that without waiting for tables, which costs time.
4. A smaller patch is possible: the four kernels alone, without the changes to pool and reader. It costs less to review, and made files then come to +54% at several workers.

## 3. Not done, and nobody's at the moment

- The i9: nothing registered, nothing dispatched. The first thing to read there is a counter of the shipped decoder, branches missed in the front on text and binaries.
- `prices/J-result.md`, `join/README.md` and `prices/M-memory.md` describe earlier, stopped candidates; `prices/P-fused.md` is the last word on Wikidata.
- The whole-call figure for Wikidata is the one above; no page of its own was written, as its candidate is stopped.
