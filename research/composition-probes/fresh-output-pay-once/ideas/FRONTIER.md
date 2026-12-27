# Frontier of ideas

Net milliseconds of the 125.77 ms x4 call, after an independent check of price, exactness and prior work. Negative is slower.
Full returns, including every objection, are in `../waves/`.

## Now, 27 December

| mechanism | x4 | state |
|---|--:|---|
| **Shared 2 KiB frames for rank queues and page tape, on the stage pools** (`../frames/`) | -0.3 to +3.2, centre +1.4 | Survives. Waits for the owner: `../frames/PROPOSAL.md`. It contains the stage pools, whose own row below is not to be added |
| **2 MiB output pages** | -9 to +16 | Barred by the owner's conditions |
| **Compact dictionary** (`../compact-dictionary/`) | -0.4 to +1.2, centre +0.4 | **Closed.** Reopens if LB64's excess on the i9 is shown to be memory stalls |
| **LB64 on the frames** | | **Closed** with LB64's STOP (`../i9-4111/`) |

Corrections to wave 3's record (`../waves/`, kept as written): "up to about 1,400 of the frames' pages are parked #3987's" is wrong, about 4,900 to 5,100 of 6,000 are. The frames drop the page
tape's zero-fill, as A2 did, which that record did not say. LB64 costs about 2,600 more pages than stock, frames or not.

## Open after wave 2

| mechanism | x4 | what decides it |
|---|--:|---|
| **Stage pools: scratch lent by the stage, not owned by the worker** (mix-1, mix-2) | +0.1 to +1.7, centre +0.9, at the i9's own line price (`../TRAFFIC.md`) | Built, exact, passed its count lines: `../proto/README.md`. The i9's traffic fits the replay's least favourable policy. Its count needs its own i9 reading. |
| **2 MiB output pages** (pages-2, outsider-1, huge-1) | -9 to +16, centre about +8; 0 where admission refuses | The time of one owned 2 MiB first touch on the i9 beside nine busy workers, and whether it boots with `init_on_alloc`. The owner's three conditions bar i9 time. See below. |
| **Idle workers empty retired scratch with `MADV_DONTNEED`** (edges-2, from pages-1) | -0.3 to +1.8, centre +0.5 | How much faster nine threads empty pages than one, on the i9. Four CPUs cannot say: 1.3 to 1.4 times with three threads here, and it needs 1.7. New unsafe on allocator memory. |

**Links on the block's own output** (cache-1, order-1) is now `decoder-composition--output-hosted-links-cliff`, another session's,
built the same day; its hold is released and the result is on `research/output-hosted-links-cliff` at e25d1887. That build is counted one worker at a time, so it cannot show what workers share. In the pool replay hosting and
stage pools remove mostly the same lines: pools 7,812, hosting 10,895 with early length, both 5,942 (QLRU, shipped 13,874).

### 2 MiB pages: why nothing here can move it

- The owner's first condition asks for the 16% loss on fragmented memory to be explained. The record blames direct compaction. Its own rows
  do not show that: three of R's eight rounds had no stall and all 400 pages, and averaged 1.21 of P. But in the same screen an arm that never
  advised, a null, scatters by 13% a round, so 1.21 over three rounds is not established either.
- What is clear is that first touches were slow without a stall being counted: 4 to 11 ms for the slowest, 29 to 98 ms of waits a
  call, against about 1 ms on clean memory. A guard that watches the stall counter would have missed them.
- This VM has no hardware counters, has `init_on_alloc` off and a different cache, so it cannot say where that time went.
- The design to price, if the owner opens it: one clear an extent, the next one cleared by whoever finds the front blocked, admitted only when free
  2 MiB blocks exceed the need by the kernel's reserves (726 to 963 blocks on the i9). Draft screen in `../waves/wave-2.json`, huge F24 to F26.

## Closed in wave 4

| idea | reason | reopens if |
|---|---|---|
| **one large fill to take dead scratch unread** (ClaimDead; `../claim/`) | Built for the link tail and the page tape, exact, safe Rust. Fills about 6,000 lines a block to avoid 2,460 to 3,360 reads, and the i9 prices a fill at 12 to 15 cycles against 20 to 24 a read: **-0.9 to +0.8 ms, centre -0.1**. The 24 December stop loses one reason, the unmeasured premise, and keeps the other, price | an i9 arm reads at least 0.5 ms faster, interval wholly below zero, with over 100 MB fewer reads. Only worth adding to a run that happens anyway |
| the same for rank-queue chunks, symbols, words, strips, dictionary, tables | half of a queue chunk is never written, and a 2,048-byte fill does not reach `rep stosb`; the rest are written in sequence, about -0.9 ms together | |
| the claim on top of the stage pools | -0.9 to +0.5, centre -0.3 | |

## Closed in wave 2

| idea | reason | reopens if |
|---|---|---|
| flush each finished tile (outsider-flush-behind), or rewrite it with streaming stores | #3936 built the flush and read 1.065 [1.035, 1.097] on a VM, 17 to 22 cycles a line. At that price it costs 4.5 to 5.9 ms for 1.5 to 4.7. Two other branches hold patches | the i9 prices a flushed line under about 5 cycles; theirs to ask |
| a worker that planned plans again unless five programs wait (mix-3) | its saving changes sign with block order; close to OM1, stopped 24 December | |
| the program buffer taken at the chase (mix-4) | -0.2 to +0.8; part of parked #3987 and of OM2 | #3987's scope is revised |
| short blocks in small buffers (audit-1, edges-1) | exact, 1,700 to 3,200 fewer faults, +0.3 to +1.0 ms, but it is #3987's, parked. No cache saving: its sign depends on order | the same |
| scratch freed early with `munmap` (pages-1) | unmapping is one at a time in a process: a second thread's one-page call waited 10 to 17 ms behind it (`../model/zap.c` and wave 2, edges 5) | |
| last finishes split between workers; scratch pages moved under the output | at most 0.35 ms; 2,200 pages against a stop line of 3,000 | |
| hyperthreads that clear pages ahead | worth nothing at ten workers, and uses threads the caller did not ask for | |
| machine facts read beside the scan (edges-3) | 0 to 0.5 ms; launch and admission belong to others. Handed over: the direct route reads files it never uses | |

## Closed on paper in wave 1

| idea | reason | reopens if |
|---|---|---|
| one tape a worker (algebra-1) | early length alone costs about 4% more lines on the real file; its core, arm Q3, was flat on the i9 |  |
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
- **#3936** (`research/output-residency`): dead scratch lines found and counted, four overlays inside one worker (O1 to O4), flush-behind stopped.
  Its i9 recipe is registered and has not run. Overlays and stage pools attack the same lines; never add them.
- **paid-inversion-climb** (`claude/kind-davinci-g6kqat`): OM1, fixed planners and finishers, and E1, paced eviction, both STOP; OM2, late buffer.
  Its handoff H2, spelling into a small ring and discarding the output, would price every cache idea at once on the i9.
- 26 December, unmerged: `ten-worker-l3-residency`, `direct-multicore-scaling`, `decode-parallel-scaling-heterogeneity`, `direct-plan-finish-split`,
  `output-hosted-links-cliff`, all under `research/`.

## Traps for whoever builds

- Rust's `alloc_zeroed` is lazy only for alignment up to 16. A 2 MiB-aligned request is zeroed in full by the caller.
- The link buffer is `max(17 * ns + 12, m)` words, not `m`.
- Early length needs a rule for growth epochs (`need != 0`) and for a capture refused after its length is out.
- Report call 1 and later calls apart: savings from untouched pages belong to the first call.

## Asked by wave 1

1. *What is the kernel doing that is not a fault?* Answered from rows already on file: 1.9 core-ms, 0.2 ms of wall (`LEDGER.md` section 4).
2. *Does the order in which buffers are reused matter?* Answered: no. First in, first out is level on the real file (`replay/README.md`).
3. *Can the workers' stages be mixed so that less is live in the shared cache?* Not by scheduling (mix-3). By lending scratch to the stage, yes (mix-1).
