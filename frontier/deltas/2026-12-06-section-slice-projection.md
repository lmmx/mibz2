claim: permutation-product-discovery--section-slice-projection
by: claude-code
outcome: dropped
evidence: research/permutation-product-probes/section-slice-projection/INVESTIGATION.md; research/permutation-product-probes/section-slice-projection/data/SHA256SUMS; registration 15f8d749

**What was asked:** Can the derived column `L_D` on `A = I(top_3gram)` be supplied from contiguous last-column slices over the backward context trie, at fewer operations than v4d's elimination steps, and how much of `L_D` does the MTF-readable slice `L[I(w)]` already decide?
**What I found:**
- Exact lemma (0 failures, 116 held-out blocks and 224 synthetic texts incl. non-primitive): each trie node `N(s)` is a contiguous row interval and `L[N(s)]` is the projection of `L_D` onto labels with suffix `s`; the recursive interleave reproduces `L_D`'s partition with no per-row walk. Totals match the prior census exactly (`k` 2,831,933, `r_D` 741,399, `σ_D` 422,571).
- D1 fails: slice pieces `Q = 16,322,911 = 1.36×` v4d's 11,996,922 steps (threshold 0.8×). D2: branching nodes cost only `Q_B = 1,552,288` (0.13×); 98.8% of the 14.95M trie nodes are unary chains, i.e. dictionary spelling. Jumping them is band composition, so the construction reduces to induction.
- Upstream: `L[I(w)]` has 46,584 runs (6.3% of `r_D`) and decides 6.27% of `L_D`'s boundaries; depth 4 reaches 7.57%, depth 8 45.0%, depth 16 74.7%.
**What changed:** frozen registration, standalone probe crate, per-block TSV with manifest, dead-ends row.
**What's next:** the routing decision lives in ~1.55M branching pieces; the only open lever is a cheaper unary-chain jump (composed run-to-run continuation). Post-hoc: 471,070 unary chains, so O(1) chain jumps would cost about 2.02M operations (0.17x v4d steps).
**Caveats:** operation counts only, no timing; `A` without the primary-row anchor.
**Incidents:** none
**Utility:** 2 | Gives an exact slice-projection description of the derived column and shows on held-out data that its routing skeleton is 13% of elimination while spelling chains are the rest; rules out MTF-slice supply beyond ~6%.
