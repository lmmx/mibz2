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
6. **Displacement.** Output evicts scratch from the shared cache. Priced at 17 to 32 cycles a refetched line. The replay
   in `replay/` gives 8,000 to 11,400 lines a block above the floor, by model and victim: 2.6 to 6.0 ms. That number is
   simulated, not read on the i9; `PREDICTIONS.md` says what would withdraw it.

So removing everything the fresh output costs beyond item 1, perfectly, is 4 + 5 + displacement: about 10 to 17 ms. **No
fresh-output mechanism, nor all together, reaches 83.88 ms from 125.77.** The decode itself has to get about 25 ms
cheaper as well.

## After wave 1 (26 December)

Twelve ideas, six mechanisms, three independent checks each (`waves/wave-1.json`, `ideas/FRONTIER.md`). The survivors that do
not overlap add to **0 to 5 ms, centred near 2**, without 2 MiB pages. 2 MiB pages are -8 to +11 ms with no known sign. The
conclusion above stands.

**Corrected the same day.** Wave 1 judged 2 MiB pages with a replay that lost too many cleared lines (`replay/README.md`). With places
right, they refetch 2,000 to 4,300 lines a block and find 10,000 to 14,000 more in L3: 1.9 to 4.0 ms, and 0.2 to 0.5 GB of extra
traffic instead of 0.8 to 1.1. On paper, 17.9 to 22.2 of faults less 5.8 to 7.1 of clearing (borrowed rate) less that leaves
**+7 to +14 ms** before waiting, admission and fragmentation. That is the only item on this page large enough to matter, and the
clearing rate is still unmeasured on the i9. With it, everything here at its best would be 17 to 31 ms of the 42 needed.
