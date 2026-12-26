# Frontier of ideas

Net milliseconds of the 125.77 ms x4 call, after an independent check of price, exactness and prior work. Negative is slower.
Full returns, including every objection, are in `../waves/`.

## Open, none ready for a prototype

| mechanism | x4 | x1 | what decides it |
|---|--:|--:|---|
| **2 MiB output pages, admitted by free-block count** (pages-2, outsider-1) | wave 1: -8 to +11. Repriced: +7 to +14 before waits, admission and fragmentation | a quarter | The clearing rate on the i9, unmeasured. The owner's three reopening conditions; i9 time is barred until they are met. Wave 1's stop line on traffic (2.9 GB) used a replay error and is void. |
| **Links leased on the block's own predicted output** (cache-1, order-1) | -0.5 to +2.3; in the pool replay 2,300 to 3,450 net lines a block | -0.2 to +0.9 | #4104's traffic run must confirm `PREDICTIONS.md`. A loss at 4 workers. The chase reads links unchecked, so a lease bug is an out-of-bounds read (B5). |
| **Scratch freed by workers with nothing left to do** (pages-1) | -0.3 to +2.1 | -0.3 to +1.8 | Real i9 stage times in a replay of the pool. Built twice, stopped twice; the new premise is thin. |

## Closed on paper in wave 1

| idea | reason | reopens if |
|---|---|---|
| one tape a worker (algebra-1) | the replayed pool changes by +265 (LRU) and -365 (random) lines, against its stop line of -1,000; programs hardly wait on ten equal cores; its core, arm Q3, was flat on the i9 | the i9 turns out to hold many waiting programs |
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

## Asked by wave 1

1. *What is the kernel doing that is not a fault?* Answered from rows already on file: 1.9 core-ms, 0.2 ms of wall (`LEDGER.md` section 4).
2. *Does the order in which buffers are reused matter?* Answered: the shipped order is the better one (`replay/README.md`).
3. *Can the workers' stages be mixed so that less is live in the shared cache?* Open, wave 2.
