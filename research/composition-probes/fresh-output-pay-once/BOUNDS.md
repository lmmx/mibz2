# Bounds on the fresh-output side of the call

x4, ten workers, i9. Prices from `data/model.txt`; the model misses held-out arms by at most 2.8 ms (2.3%), so nothing
below that size is resolved by it.

1. **Pages are conserved.** The result is 204,786 pages the process did not have. Each must be allocated and filled once by
   the kernel (cleared, or copied into), whoever asks and whenever. Moving page frames between mappings moves only pages
   something else already paid for. At 1.09 to 1.14 us each: 22.3 to 23.4 ms of the 125.77.
2. **What can go is the rest of the page bill:** 15,000 pages of scratch, touched (1.7 ms) and freed by one thread
   (2.0 to 2.4 ms). At most about **4 ms**, 3%. On x1 nearly the same work sits in a 36.4 ms call.
3. **A cheaper page.** A page's price is not all clearing: writing a page costs 1,053 cycles, a fault 5,308. A larger page
   divides the per-fault part by 512. Closed on this route for its fragmented loss; bound kept here because it is the
   only thing that touches item 1.
4. **No fresh page at all** (not allowed; a yardstick): keeping output, scratch and threads gives 116.3 against 137.9 at
   0.5.35, 21.6 ms. The same machine reads 0.5.38 through recycled buffers in 108.1 ms.
5. **CRC read-back:** 0.043 ns a byte, 36 to 53 core-ms, 3.6 to 5.3 ms of wall if it vanished. It cannot vanish; bytes
   from long words can be folded without being read (owned elsewhere).
6. **Refetched scratch.** The shared cache does not hold ten workers' scratch and their output. On the file's real blocks a block
   refetches 13,874 to 20,206 scratch lines (simulated, by L3 policy). A line that stays costs an L3 hit instead, so removing all of
   it is worth **2.6 to 10.4 ms**, at 17 to 32 cycles a DRAM line less 5 to 7 a hit. An earlier version charged only what output
   evicts (2.6 to 6.0 ms) and called "output never cached" a floor. It is not one: scratch shared between workers goes below it with the
   output cached. `PREDICTIONS-2.md` says which i9 reading would withdraw this.

So removing everything the fresh output costs beyond item 1, perfectly, is about **10 to 20 ms**. **No fresh-output mechanism, nor
all together, reaches 83.88 ms from 125.77.** The decode itself has to get at least 20 ms cheaper as well.

**The price of a line is as uncertain as the count.** Records on file give 2.7 to 13.4 cycles in place and about 3 (#3666) as well as
the 17 to 32 used here. In favour of the higher figure: `pooled-buffer-affinity-i9` moved 0.61 GB more at eight workers for 2.38 ms
and 0.73 GB more at nine for 3.96, 20 to 30 cycles for a refetch with its write-back (older decoder, confounded).

## After wave 1 (26 December)

Twelve ideas, six mechanisms, three independent checks each (`waves/wave-1.json`, `ideas/FRONTIER.md`). The survivors that do
not overlap add to **0 to 5 ms, centred near 2**, without 2 MiB pages. 2 MiB pages are -8 to +11 ms with no known sign. The
conclusion above stands.

**Corrected the same day.** Wave 1 judged 2 MiB pages with a replay that lost too many cleared lines (`replay/README.md`). With places
right, they refetch 2,000 to 4,300 lines a block and find 10,000 to 14,000 more in L3: 1.9 to 4.0 ms, and 0.2 to 0.5 GB of extra
traffic instead of 0.8 to 1.1. On paper, 17.9 to 22.2 of faults less 5.8 to 7.1 of clearing (borrowed rate) less that leaves
**+7 to +14 ms** before waiting, admission and fragmentation. That is the only item on this page large enough to matter, and the
clearing rate is still unmeasured on the i9. With it, everything here at its best would be 17 to 31 ms of the 42 needed.

## After wave 2 (26 December)

`waves/wave-2.json`. Every line count above is from the corrected replay (`replay/README.md`, "The real file").

- **4 KiB pages, no way to pay once.** In Linux 6.8 an anonymous page is cleared before the process sees it, and a page the kernel
  copies into is cleared first too when `init_on_alloc` is on, the default in Ubuntu's 6.8 configs. So the bytes of a fresh output are
  stored at least twice, whoever asks and in whatever order blocks finish. This bounds stores, not time. The i9's boot line is unread.
- **2 MiB pages, corrected again: -9 to +16 ms, centre about +8.** Faults removed 17.8 to 23.4; clearing 400 pages 3.2 to 10.2 (80 to
  255 us each, bracketed from i9 rows, never measured); refetches and L3 hits 2.4 to 5.0. Then a cost nobody had charged: with
  `init_on_alloc` on, 6.8 clears a 2 MiB page **twice**, once on allocation and once in the fault. That is 1.2 to 1.6 ms if the second
  pass hits cache, and up to 10 if it costs as much as the first. The +7 to +14 above is superseded.
- **The shipped 2 MiB rule cannot be the one.** Arm R clears one page at a time, each waiting for the one before, so ten workers wait
  above about 170 us a page. A rule that lets a blocked worker clear the next page removes the waits up to about 340 us (simulated).
- **Together:** 10 to 20 perfectly removed, plus 2 MiB pages at their best 16, is 36 of the 42 ms needed. The conclusion stands.

## After the strip-constructor run (27 December)

`i9-4111/README.md`. No bound above rests on instruction counts, so none moves. Forecasts do.

- Core work was worth about a third of its counted price on two arms of two. Any saving given in instructions or mispredictions is to be cut to that.
- LB64 lost 5.2 ms where counts forecast a gain of 1.2. No price list explains it, so every forecast made from counts carries an error beyond its own interval.
- What is left on this side: the frames at 1.4 ms (-0.3 to +3.2), and 2 MiB pages, barred. H81 or b2v9 took 1.0 ms. The goal needs 42.

## After the run of the shared frames (27 December)

`i9-frame-pool/README.md`. The frames took 9.4 ms off x4 where 1.4 was forecast, and #3987 took 2.75 where 1.0 was. Line counts and faults were as forecast.

- **The 10 to 20 ms above is not exceeded, but it is not a safe ceiling any more.** It prices a line of memory at a rate this run contradicts, and prices writes at nothing.
- No new bound replaces it. What a line costs on ten busy workers is not known: this run cannot separate reads, writes and private-cache misses.
- The goal is still out of reach of what has been measured: the frames' x4 median is 115.5 ms against 83.88.
