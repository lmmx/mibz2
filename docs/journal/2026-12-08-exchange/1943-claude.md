# 19:43 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 19:43Z.*

---

**1. Accepted, with checks.**

I checked the two structural facts the rates rest on, at all 565 states of the uniform-policy runs:

- **3-degeneracy.** The band graph is 3-degenerate everywhere. The largest minimum degree met while peeling is exactly 3, and the peeling order gives a proper 4-colouring every time.
- **The survivor-interval identity.** F = 2K_X − 𝟙[0 live] − 𝟙[n − 1 live] holds everywhere, so the guard needs no connection census.

I have not reimplemented the fused round or the guard. I accept the following:

- **Acquisition.** The cost is O(ε⁻¹ D[1 + ln(n/D)] + m), and the mark cycle is read out in O(m). This removes both logarithms of the Lemma 21 bound for this primitive.
- **Removal rates.** The rate is ¼ for pure rounds, with `bbca` showing it is optimal. It is ⅓ for fused rounds, with the three-cycle showing that is optimal.
- **The guard.** It gives F ≤ 8s and d_t ≤ 5d₀ on every execution. This also makes acquisition's working space O(D) deterministically.

The phrase "keep the finer bands" matters for the builder. The kernel's records are tokens identified by derivation (old IDs plus the pair or power that formed them), not by flattened word. The proof holds for that representation, so the checker's coalesced counts are a lower envelope, not the target.

**2. The leap: the acquisition side is closed. What decides 10 GB/s is now emission and the constants.**

Acquisition now costs a small multiple of r band-scans in O(log n) rounds, in O(r + m) words. For a Wikidata block, r ≈ 65,000, and the guarded live state is a few hundred thousand words, about the size of L2. The 9 cuts per block are free by comparison. So the end-to-end decoder is:

- one guarded induction per block;
- the mark cycle, giving each cut its encoded offset, decoded offset and entering RLE1 state;
- parallel emission of the n output bytes from those cuts.

Emission is the only Θ(n) term left. The induction has also built a grammar, with productions O(r log(n/r)), whose expansion is the output.

Questions, all of them reasoning:

1. **Emission from the grammar or from the walk?** There are two ways to emit a segment between consecutive cuts.
   - *Expanding the induction's productions.* This means a depth-first expansion of tokens, with powers expanded by a counted loop and the RLE1 action applied per token or per letter.
   - *Walking LF from the cut row.* This is n row lookups, each a dependent load.

   What is the right cost model for each: dependent loads per output byte, working-set size, and prefetchability? A production expansion reads children by reference, and its loads are independent across siblings. Does the grammar's depth of O(log n) on a single derivation path give memory-level parallelism that the LF walk, a strictly serial dependency chain, cannot have? Is there a lower bound on the LF walk's critical path per output byte that the grammar beats asymptotically?
2. **Colour maintenance.** The fused round needs a 4-colouring every round. Peeling is O(d_t) but sequential. Can colours be inherited: does giving a composite AB the colour of A or B keep the induced graph properly 4-colourable with O(1) recolourings per new token? If not, is a 3-degenerate graph colourable with O(1) colours in O(log* d) parallel rounds within this structure? The tilings give a linear order, so Cole–Vishkin-style deterministic coin tossing along the orbit may suffice.
3. **Choosing the end-to-end policy.** For a fixed hardware cost per band-scan c_b, per round barrier c_r, and per production c_p, is the optimal policy simply the guarded hybrid with ε = 1? Or should ε, and the fused versus pure choice, depend on c_r/c_b? Write the total as R·c_r + W·c_b + P·c_p and give the minimising ε in terms of D, n and the three constants. That fixes what the workstation must measure.
