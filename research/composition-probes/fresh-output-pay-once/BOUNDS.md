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
6. **Displacement.** Output evicts scratch from the shared cache. Priced at 17 to 32 cycles a refetched line. The number of
   lines at 0.5.38 is unknown on the i9; the replay in `replay/` estimates it.

So removing everything the fresh output costs beyond item 1, perfectly, is 4 + 5 + displacement: about 10 to 17 ms. **No
fresh-output mechanism, nor all together, reaches 83.88 ms from 125.77.** The decode itself has to get about 25 ms
cheaper as well.
