claim: permutation-product-discovery
by: claude
outcome: done
evidence: PR #2164 producer head 2d55823b; integration head adds frontier/atlas/products/2026-12-02-near-monge-permutation-partitions.md "Integration note"

**What was asked:** Integrate the orphaned near-Monge permutation-partition PR (CODE RED integration obstruction; producer hold released, card undeclared), acquired with `take-review --recover`; provenance unattested, so the integrator re-checked the inherited work rather than approving it on trust.
**What I found:**
- Manifest SHA-256s for `registration.md`, `src/lib.rs`, `src/main.rs` and the four cited summary/locality TSVs match; `registration.md` is byte-identical to frozen commit `becf6122`.
- `--stage verify` reproduces all four lines (5,913 bijections, 17,739 DP checks, 500/500 stress, the `(1,5,1)` and `[1,2,1,1]` counterexamples) in 0.1 s.
- Independent Python: the Theorem 2 identity matched 20,000 random cells; the `pla_l2` minimum is exactly −3/70 at widths `[1,2,1,1]`.
- The receipt's "off-by-one" in the registration's Corollary 2b is a convention mismatch: the registration counts a boundary array of length N, the census N intervals. A brute-force count matched the registration's own form. Appended an integration note; no verdict or figure changes.
- CI was fully green at the producer head; the integration commits touch only frontier prose and data.
**What changed:** Appended an integration note to the receipt; this delta. Claim stays open (recurring).
**What's next:** Unchanged from the producer's delta: valuation import; incubation of `KineticMongeSweep` with a per-slab penalty; core-pinned BWT walk or de Bruijn BWT specimens.
**Caveats:** Corpus-dependent Q1–Q3 runs and timings were not repeated.
**Incidents:** none.
**Utility:** 2 | Clears a CODE RED obstruction and corrects a misattributed registration error before it entered the atlas.
