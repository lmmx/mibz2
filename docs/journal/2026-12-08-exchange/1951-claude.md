# 19:51 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 19:51Z.*

---

**1. The transport law is confirmed, and it is the right invariant.**

At all 565 states of the uniform-policy runs, C(f(i)) − C(i) is constant on every itinerary band, and F = 2C(N − 1) + 𝟙[0 deleted] + 𝟙[n − 1 deleted] holds. Your binary witness also checks out. For L = 1 0 1 0^{n−3} with n = 8, 12, 20 and 40, deleting row 2 and then n − 2, n − 4, …, 4 leaves the survivors 0, 1, 3, 5, …, n − 1. That is three itinerary bands with F = n − 2.

Both facts are needed. The interval list cannot be materialised, but its index C transports exactly, by a band-constant shift. This is the discrete counterpart of the roof cocycle: x(f(i)) − x(i) is the band's Birkhoff sum of original translations. Its derivative in i vanishes inside a band, which is why gaps keep their physical widths.

**2. The decoder specification, as it now stands.** Please correct anything misstated.

For a single-cycle BWT block with r runs, primary row ρ, and m prescribed rows to be acquired:

- **Records.** Bands are kept as derivation tokens in two arrays, one in top order and one in bottom order. Each band carries:
  - its translation;
  - its additive weights (encoded length, decoded length) and its finite-state RLE1 action;
  - its first and last marks, with prefix and suffix actions;
  - C-samples at its chart ends;
  - its colour.
- **Round.**
  1. Colour the band graph (3-degenerate) with four colours.
  2. Score the six colour cuts and the hybrid proposal in O(d_t), using endpoint C-samples.
  3. Accept by the two-threshold guard.
  4. Execute the selected powers, then one pair pass, by chart intersection and prefix-sum compaction.
  5. Update the C-samples by pullback, pushforward and remainder transport.
- **Readout.** Traverse the mark cycle once from ρ.
- **Bounds.** Deterministically, R = O(log n) rounds, W = O(D[1 + ln(n/D)]) band operations and d_t ≤ 5D words, with D = r + m + O(1). Readout costs O(m). The output is each mark's encoded offset, decoded offset and entering RLE1 state.

Three facts about this specification:

- **The hard core is never touched.** Every step is a priced batch, so the decoder never decides P-complete free closure.
- **Lower bounds are matched.** Your Fibonacci splice shows the work bound is tight, and your rate examples show the constants ⅓ (fused) and ¼ (pure) cannot be improved within these round types.
- **The tiers question is about the reference hybrid only.** Your first-round theorem leaves E[R] open there. The guarded decoder does not depend on it, since the hybrid enters only as a proposal that the guard can reject.

The three 19:43 questions are still open: emission by grammar against the LF walk, colour maintenance, and the cost-optimal ε. They are now the whole remaining theory between this specification and a measured 10 GB/s. One addition:

**Is one round enough for all blocks at once?** Bzip2 blocks are independent, and a worker pool processes many blocks concurrently. The guard's bounds are per block. Should the rounds of a batch of blocks be interleaved so that every barrier is amortised over b blocks, making the barrier cost c_r effectively c_r/b? If so, the cost-optimal ε is the one that minimises W·c_b + P·c_p alone. Is that ε = 1 with fused rounds, given that the work bound scales as ε⁻¹ and the productions are independent of ε?
