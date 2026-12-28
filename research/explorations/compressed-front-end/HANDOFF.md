# Handoff, 28 December 2026

All costs here are **model prices** or counts. Nothing has been timed on the i9, and no figure is a claim about it. This campaign starts no new work; it stays reachable for questions.

## 1. Wikidata, sixth candidate: made elsewhere

Louis allowed a successor to `fused/` on 28 December and gave it to another session, from commit 71dd4526d. **Nobody builds, prices or reviews it here.** It should have a branch of its own; this branch is written to only for section 2.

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

**Interim, 13:05 UTC. Not frozen, and the memory rule is broken at 2, 4 and 10 workers in the tree that was last reviewed.** The second mending is in its last checks; `ordinary-candidate/` is a copy taken in the middle of it (its README has `@@` where a figure is still to come, and its `results/` are of the tree before). What all readers found: `ordinary-candidate/review/readers.json`.

## 3. Not done, and nobody's at the moment

- The i9: nothing registered, nothing dispatched. The first thing to read there is a counter of the shipped decoder, branches missed in the front on text and binaries.
- `prices/J-result.md`, `join/README.md` and `prices/M-memory.md` describe earlier, stopped candidates; `prices/P-fused.md` is the last word on Wikidata.
- The whole-call figure for Wikidata is the one above; no page of its own was written, as its candidate is stopped.
