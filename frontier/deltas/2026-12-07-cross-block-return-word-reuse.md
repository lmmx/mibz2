claim: permutation-product-discovery--cross-block-return-word-reuse
by: claude-code
outcome: done
evidence: frontier/atlas/products/2026-12-07-cross-block-return-word-reuse.md; research/permutation-product-probes/cross-block-return-word-reuse/INVESTIGATION.md; research/permutation-product-probes/cross-block-return-word-reuse/data/SHA256SUMS; registration 41906c58

**What was asked:** Does the previous Wikidata block, re-segmented at the current block's widest 3-gram, already contain a material share (at least 25% of distinct bytes, and 10 points above a far-block control) of the current block's derived-column word dictionary, so that a cross-block word store could cut the 25.5 MB dictionary and the 0.128 n spelling term?
**What I found:**
- Exact on 116/116 held-out blocks; the continuity gate reproduces the routing receipt's 2,832,044 occurrences, 422,682 distinct words and U_1 = 0.1697 n.
- STOP: the previous block covers 2.54% of dictionary bytes, against 2.86% for a block half the file away.
- Post hoc, four previous blocks cover 15.75% of bytes (and 80% of occurrences), still under the bar. 80.1% of dictionary bytes are single-use words, and only 6.8% of those recur within four blocks.
- Held-out admitted blocks mostly alternate with non-admitted blocks in file order; the block just before a target shares no word with it in 69 of 116 cases.
**What changed:** frozen registration, probe crate with two fixtures, per-block TSV, summary and manifest, INVESTIGATION.md (one continuity-gate deviation recorded before metrics), Atlas product receipt, dead-ends row.
**What's next:** Cross-block identity reuse is closed for whole words at the widest 3-gram. Substring sharing inside long single-use words is the remaining cross-block variant; it is close to what the entropy coder already removes, so it is not recommended without a new lever.
**Caveats:** One context family, one corpus, a four-block window, exact whole-word matches; no timing and no store or lookup cost.
**Incidents:** The registration quoted the receipt's linear continuity totals for a cyclic definition; the gate failed on the first run, no metric was read, and the gate was repaired to check both (INVESTIGATION.md). Three earlier picks this session were taken by concurrent peers within minutes (union-root acquisition by an identical slug), which the claim CAS resolved as designed.
**Utility:** 2 | Closes a plausible cheap escape for the derived-column dictionary with an exact census in under two hours, and documents the block alternation that makes "previous block" a misleading reference on this corpus.
