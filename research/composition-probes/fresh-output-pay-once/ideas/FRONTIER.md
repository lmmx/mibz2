# Frontier of ideas

Net milliseconds of the 125.77 ms x4 call, after an independent check of price, exactness and prior work. Negative is slower.
Full returns, including every objection, are in `../waves/`.

## Open, none ready for a prototype

| mechanism | x4 | x1 | what decides it |
|---|--:|--:|---|
| **2 MiB output pages, admitted by free-block count** (pages-2, outsider-1) | -8 to +11 | -2 to +2.8 | Base memory traffic in #4104's registered run: above about 2.9 GB, close. Then the owner's reopening conditions; only the first is answered. |
| **Links leased on the block's own predicted output** (cache-1, order-1) | -0.5 to +2.3 | -0.2 to +0.9 | The same run must confirm `PREDICTIONS.md`. A loss at 4 workers. The chase reads links unchecked, so a lease bug is an out-of-bounds read (B5). |
| **Scratch freed by workers with nothing left to do** (pages-1) | -0.3 to +2.1 | -0.3 to +1.8 | Real i9 stage times in a replay of the pool. Built twice, stopped twice; the new premise is thin. |
| **One tape a worker** (algebra-1) | -1.0 to +1.3 | -0.6 to +0.5 | The free list replayed as it really runs. Its core, i9 arm Q3, was flat on x4 and slower on x1. |

## Closed on paper in wave 1

| idea | reason | reopens if |
|---|---|---|
| huge pages for scratch (pages-3, outsider-2) | about half the pages in the slab would never be reached, and clearing them costs more than the faults removed | lanes sized to real use fit two extents a worker |
| demand-zero rank queue (cache-2, order-2) | exact, safe, +0.15 to +0.4 ms on a first call; already built and parked in #3987 | #3987's scope is revised |
| demand-zero links (order-2) | the pages are used; no fewer were counted | |
| tape in the far end of the block's own output (order-3) | saves less than hosting links, excludes it, and Q3 already removed the private tape for no gain | links are ruled out and the traffic predictions hold |
| CRC lanes carried across small tiles (algebra-2) | at most 0.39 ms; the 4 to 16 KiB tiles were built before and lost | |
| spelling in the chase's idle lanes (algebra-3) | its proposer's own centre is zero | |
| scratch reserved once at its format bound (pages-1, optional part) | belongs to #3987 | |

## Prior results that master's `dead-ends.tsv` does not show

- **Arm Q3**, i9, 17 December (`docs/journal/2026-12-17-bwt-interval-rle1-tilecrc-spell-readback.md`): length published before the
  chase, slice taken at once, tape in worker scratch, spelled by the same worker. 1.0046 [0.9966, 1.0127] on x4, 1.0126
  [1.0054, 1.0198] on x1 against the deferred form that shipped.
- **call-scratch-acquisition** (#3987): 27% fewer faults beyond the output, time unresolved, parked. Unmerged branch.

## Traps for whoever builds

- Rust's `alloc_zeroed` is lazy only for alignment up to 16. A 2 MiB-aligned request is zeroed in full by the caller.
- The link buffer is `max(17 * ns + 12, m)` words, not `m`.
- Early length needs a rule for growth epochs (`need != 0`) and for a capture refused after its length is out.
- Report call 1 and later calls apart: savings from untouched pages belong to the first call.

## Asked by wave 1, taken up by wave 2

1. What is the kernel doing in the call that is not a fault? (49 core-ms at 0.5.35)
2. Can the workers' stages be mixed so that less is live in the shared cache at once?
3. Does the order in which program buffers are reused matter? Two tape addresses a worker instead of one add 1,150 to 1,640
   refetched lines a block in the replay.
