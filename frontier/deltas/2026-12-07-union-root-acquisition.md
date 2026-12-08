claim: permutation-product-discovery--union-root-acquisition
by: claude-code
outcome: done
evidence: frontier/atlas/products/2026-12-07-union-root-acquisition.md; research/permutation-product-probes/union-root-acquisition/INVESTIGATION.md; research/permutation-product-probes/union-root-acquisition/data/SHA256SUMS; registration 9e2eb9ed; probe d79d4723

**What was asked:** take one, preferring permutation atlas discovery. I took the question
derived-acquisition-by-composition left open: does eliminating `L` once to the union `A_U` of the
first-letter sections the 16 widest 4-grams need, then splitting it, amortise root acquisition?
**What I found:**
- Exact on 116/116 held-out Wikidata blocks; the separate-root route reproduces the earlier
  `first_letter(16)` exactly in both metrics.
- U1 PASS: union root plus row-balanced halving acquires the ~12 needed first-letter columns in
  `0.3145 n` `E_sub` steps, `0.1969×` separate eliminations (`1.5970 n`); every block passes.
- U2 PASS: all 16 target columns cost `0.554 n`, `0.30×` the earlier tree and first-letter routes.
- Mechanism: `E(L → A_U)` costs `0.083 n`, less than a single-letter root; the separate roots paid the
  shared complement 12 times, and the all-`σ` halving paid to separate 76 unneeded letters.
**What changed:** frozen registration, probe crate (engine copied verbatim), raw per-block TSV,
summary and manifest, INVESTIGATION.md, findings.tsv, Atlas product receipt.
**What's next:** under lead 0r these `57.84M` steps are still `4.27×` Open's `13.53M` edges and
displace none by themselves; a shared multi-column root only matters if it can be paid inside the
Open edges it displaces.
**Caveats:** Exact operation counts in the registered band-elimination model; `E_hop` not defined
for multi-interval targets in the copied engine (recorded deviation); interval discovery and spelling
uncharged; steps are not time.
**Incidents:** none
**Utility:** 2 | Removes the "first derived column" obstruction for multi-target acquisition in the band model (5× cheaper roots), without changing the lead 0r economics.
