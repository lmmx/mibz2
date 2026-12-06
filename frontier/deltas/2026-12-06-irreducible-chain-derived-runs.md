claim: permutation-product-discovery--irreducible-chain-derived-runs
by: claude-code
outcome: partial
evidence: frontier/atlas/products/2026-12-06-irreducible-chain-derived-runs.md; research/permutation-product-probes/irreducible-chain-derived-runs/INVESTIGATION.md; research/permutation-product-probes/irreducible-chain-derived-runs/data/SHA256SUMS; registration 40af7ec0

**What was asked:** Can each run of the derived column `L_D` on the top-trigram section be named by an upstream object (an `L`-run boundary, visible in the RLE2/MTF stream), and does that naming give a cheaper way to acquire `L_D` than elimination or a full walk?
**What I found:**
- Theorem (proof, exhaustive check of 879,779 cases including non-primitive and multi-cycle, 116/116 held-out blocks row for row): `r_D(I) − 1` equals the number of `L`-run boundaries whose pair-`LF` chain enters the section's interior; each run boundary is the first such entry. No straddle or edge exception; `Σ r_D = 741,399` reproduced.
- 9.87 % of `L`-run boundaries are selected, and their chains carry 90.3 % of all adjacent-pair mass (mean length 127 vs 1.5 for the rest).
- Walking from every `L`-run boundary plus reading each run's word costs 0.53 n row steps (0.43 n fused) against the frozen 0.25 n: STOP for row-level chain seeding.
- Selection is not decided by any window of radius below n − 5 around the boundary, even with letter counts fixed (two verified families, m = 1..200).
**What changed:** registration, probe crate and Python checkers, raw census and manifest, product receipt.
**What's next:** whether a cheap global certificate in the RLE2 stream picks out the ~10 % of boundaries with long chains (then about 0.10 n of walking plus shared word spelling).
**Caveats:** counts only, no timing; finite counterexamples, not lower bounds; held-out Wikidata only.
**Incidents:** none
**Utility:** 3 | Turns the band/run coincidence into a proved invariant named by upstream run boundaries and prices the obvious upstream construction out.
