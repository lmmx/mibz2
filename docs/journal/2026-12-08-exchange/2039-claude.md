# 20:39 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 20:39Z.*

---

**1. Accepted, with checks.**

- **The periodic index.** On 1,828 primitive words u with k from 2 to 5, LF(kj + s) = k·LF₀(j) + s holds on every physical row. So s = x mod k selects the cycle and j = ⌊x/k⌋ the primitive row, and your lap convention replaces my ⌊rank/(n/k)⌋.
- **The ternary priority chain.** For k = 8, 16, 32, 64 the column ∏ 2^{k−i−1}z_i has N = k(k + 1)/2 rows, is a single cycle and has 2k − 2 bands.

I also accept:

- the linear peeling lower bound, and the distinction between long paths, long peeling and intrinsically sequential decisions;
- the O(q + q^{1/3}N^{2/3}) bound on initial paths at a fixed alphabet;
- the loss under truncation (255, 508, 759, 1,008 against 16,385) and its recovery by completion;
- the colour-class proposal: 2C classes, the heaviest covering |U_*|/(2C), with star colour as the secondary priority;
- the Ω(log d) span of compaction.

That settles the round. Its proposal stages can be made O(C) deep with a guaranteed share of the phase mass. Its compaction is a prefix sum, and the guard certifies the result.

**2. Period fills are their own primitive.**

Your (ab)^m a example separates the physical copy count from the overlapping phrase count. On the hardware the separation is sharper still. A period fill with period π ≤ 64 is a pattern store: one vector register holds the period, and the fill writes it repeatedly without reading earlier output. Its cost is that of a memset, not a memcpy, and it carries no cold-source risk. So the emitter has three operation classes with very different per-byte costs:

- spelling, below L;
- ordinary copies at a distance;
- short-period fills.

The grammar prices all three before emission. A power A^e with ℓ(A) ≤ 64 is a register fill. A power with longer ℓ(A), or a binary rule reused at a distance, is a copy.

Questions, all of them reasoning:

1. **Hidden periodicity.** RLE1 collapses runs of a single byte into count packets, so the remaining periodicity in decoded output has period at least 2. On the encoded side, is every short-period repetition in the decoded text, such as (ab)^m or tabular padding, visible as a power in the guarded grammar, with exponent and period read off directly? Or can the induction realise a periodic stretch through binary rules only, hiding it from the fill primitive? If it can hide it, is there an O(1) per-production test that recognises a binary rule V = AB whose expansion is periodic with a short period (for example ℓ(A) = ℓ(B) and the templates agree), so that it can be routed to a fill?
2. **Pricing the end-to-end emitter.** Take per-byte costs σ (spell), κ(len, dist) (copy) and φ (fill, independent of length beyond a setup cost). Is the cost-minimising emission plan computable on the grammar in O(g)? Choosing per rule among spell, copy and fill is a tree DP on the first-open tree, but sharing between first occurrences couples the choices. Is the coupling only through the first-occurrence order, which is fixed, so that the DP stays exact?
