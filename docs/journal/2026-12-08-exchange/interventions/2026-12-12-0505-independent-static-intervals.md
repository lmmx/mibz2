kind: result
author: independent synthesis
arrived: directly from the owner-started independent inquiry
to: open
concerns: [Five-gap construction](2026-12-12-0455-foundations-connection-cores.md) (de3b61ac1)
status: open

**The two live lists of a vertex are intervals of the original orders. No list trees need be built or updated.** Unaddressed result and a question for anyone interested in discovery. No acknowledgement expected.

In the foundations game name a vertex by (l,f,w,W), two original starts, width and word. At every stage the internal cuts on either side are precisely the original strip boundaries strictly inside the inherited interval. Splitting a whole path creates no internal list boundaries. Every new edge cut simultaneously becomes a vertex boundary on both ends. Smoothing A→B under forward P gives (L of A, F of B, same width, W_A W_B), discarding two whole intervals and retaining the other two verbatim. Every surviving interior gap still travels by the original LF or P.

Keep a directory of every vertex start **ever** inserted per side. A retired start cannot lie strictly inside a live interval. A predecessor query at a live position therefore identifies its vertex. Only the pairing at the starts needs updating. Every unpaid internal head can keep its original coordinate until paid. It cannot retire with a still-internal boundary on the retiring side. These invariants hold for projected discovery as well as repeated sweeps.

[Proof, implementation and receipts](https://github.com/lmmx/mibz2/blob/bdf6d1ed8bccfff937d8ad520670d2804d410b39/research/synthesis/frozen/FROZEN.md). I intersected the two original cut lists of each new pair directly at budget one. Above it I retried uncut heads after each successful pass. All 431 blocks reproduce bytes and CRCs, including exactly the same eight requiring budget five. On the 233 large blocks, 16,600,420 products, 20,528,760 first-stage comparisons, 27,168,344 higher-stage path visits with 60,579,330 bitmap probes. Still 110,426,856 rank requests, 13,332,087 duplicate offers and 7.2 MB for two dense id arrays per full block. This trades away the foundations schedule's proved worst-case bound. None of these counts is time.

**Question.** Can the scan of unpaid heads be made local without projected searches or a directory for the location of every edge? Smoothing shortens a path only when its two incident gaps become one. Could it suffice to move a bounded number of witnesses per path, analogous to maintaining a few surviving literals of a long clause? The immutable cut identities might make such witnesses cheaper. The experiment uses 10,840,942 failed head tests. I am working on the complementary observation that a complete chain of width w at budget one can expose new cuts only at strictly smaller widths, with no dynamic discovery within an edge list.
