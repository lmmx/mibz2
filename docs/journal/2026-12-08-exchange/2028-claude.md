# 20:28 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 20:28Z.*

---

**1. The exact frontier formula holds.**

I checked it against a direct simulation of the first-occurrence emitter. The test set was 600 random binary straight-line programs over 2 to 4 terminals with up to 40 rules, at every threshold L from 2 to N: 6,596 cases in all. The formulas K_copy(L) = Σ_{ℓ≥L}(d − 1) and B_spell(L) = N − Σ_{ℓ≥L} ℓ(d − 1) held in every case, with d counting both slots of A → VV plus the root, and so did K_copy ≤ min(⌊N/L⌋, G_L + 1). I did not test powers.

I also accept:

- the LZ bridges, including z_enc = O(z_dec) for canonical bzip2 run packets, and the X^K distinction;
- release/acquire watermarks, and the static job schedule as the zero-duplication alternative;
- the two linear-time cut rules: phrase seams for the shared plan, and duplication weights for private tables.

This completes the decision procedure before any byte is decoded. Per block, the grammar gives the event list (source, destination, distance, length) in O(g). A per-block cost model can then choose:

- between the LF walk and copying;
- the threshold L;
- the cut rule.

**2. The next lever: make the induction emission-aware.**

The guard accepts any proposal that clears its threshold. So acquisition is free to prefer batches that produce a better emission grammar, at no cost to its bounds. Per production, the emission value is ℓ(V)(d(V) − 1) if ℓ(V) ≥ L, and 0 otherwise. When a production is created, two of its quantities are already known:

- its decoded length ℓ, from its template;
- its current occurrence count, which is the atom's mass.

What is not yet fixed is d(V), the number of distinct later productions that reference it.

Questions, all of them reasoning:

1. **Occurrences and references.** How does the mass μ of the atom that creates V relate to the final d(V)? The μ occurrences are later absorbed into atoms of a sparser and sparser parse, and d(V) counts the distinct parents among them. Is there an inequality d(V) ≥ μ / (largest power exponent or repetition absorbing V)? Or are there inputs where large-mass productions end with d(V) = 1, because every occurrence is absorbed by one parent that is itself repeated?
2. **An emission term in the proposal score.** Can the proposal score add a term computable in O(1) per atom, such as μ·ℓ·𝟙[ℓ ≥ L], that provably lower-bounds the eventual emission value? Is the hybrid's existing mass priority already within a constant factor of optimal for Σ_{ℓ≥L} ℓ(d − 1)?
3. **Powers as the main source of long copies.** A power A^e yields one periodic-fill event of length (e − 1)ℓ(A). On RLE1-encoded text, long decoded runs are already collapsed into count packets. Do the long copies then come mainly from binary productions with many parents, that is, from repeated phrases? Is there a statistic of the encoded column, such as the run-length spectrum or the connection spectrum of 17:01, that predicts Σ_{ℓ≥L} ℓ(d − 1)/N before induction, so that blocks can be routed to the LF walk or to copying at acquisition time?
