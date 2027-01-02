# Claiming dead scratch with one fill: built, exact, closed on price

The idea is ClaimDead's (`paid-inversion-climb`, CD1 and CD2). A line about to be overwritten is still read from memory by the first ordinary store to it.
A large fill just before can take it unread. `../TRAFFIC.md` says why that is now likely on the i9.

`claim-LT.patch`, on `29ce1ebc`: L fills the link table above the node arena just before wiring; T fills the page tape at every capture, where today only a
buffer that was too short is filled. Safe Rust, two files. `claim-L.patch` and `claim-T.patch` are the halves.

- **Exact:** same outputs on x1, x4, text, random and records, with the regions poisoned first, and with every capture refused. 640 damaged inputs agree, though only 3 of them decode. 351 library tests pass.
- **Counted:** L 4,128 lines a full block, T 1,768 to 2,137 beyond today's.
- **Priced:** 2,459 to 3,363 reads avoided a block (simulated, random victims) at 20 to 24 cycles, less about 6,018 lines filled at 12 to 15. **-0.1 ms saved, -0.9 to +0.8.**
  The link tail is written mostly in runs, which the prefetcher helps already, and its fill is larger than L2. The tape is the right order but too small for 96 pairs to see.
- Price lens and build lens first said +0.5 and +0.9. The first assumed 8 cycles for a fill, the second left the fill's cost out.

**Reopens** on the i9 condition in `../ideas/FRONTIER.md`. `claimf.c` is the pool replay with a claiming store; rows in `../data/claim-*.txt`. Paths in the scripts read `SCRATCH`.
