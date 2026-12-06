claim: permutation-product-discovery--long-chain-global-certificate
by: claude-code
outcome: done
evidence: frontier/atlas/products/2026-12-06-long-chain-global-certificate.md; research/permutation-product-probes/long-chain-global-certificate/INVESTIGATION.md; research/permutation-product-probes/long-chain-global-certificate/data/SHA256SUMS; registration 808ef8cf

**What was asked:** Derived-BWT campaign lead 2: is there a cheap global certificate for the ~10 % of `L`-run boundaries whose chain reaches the section, and does chain-seeded acquisition then come under the frozen 0.25 n?
**What I found:**
- Theorem (exhaustive, 883,188 cases, independent of `LF`): the chains are the r-index's Φ-phrases, so `r_D(I(w)) − 1` counts the phrases holding a non-top occurrence of `w`. The exact certificate is the run-boundary suffix-array samples.
- Those samples cost about Cells' own induction (1.68–1.87 r, 0.121 n). Given them, boundary walking drops 3.9× (`|I|` instead of `Σ(h+1)`), but the total with shared spelling is 0.276 n: FAIL. A free certificate gives 0.155 n, still above OpenCells' 0.130 n.
- Cheap run-shape certificates from the RLE2 stream cannot keep 99 % of hits while discarding half the boundaries (best in-sample: 28.1 %).
**What changed:** registration, Python exhaustive checker, census crate (earlier probe's census plus Q2/Q3), raw census and manifest, product receipt, dead-ends row.
**What's next:** spelling is the remaining term (0.128 n even suffix-shared): can derived letters travel along Φ copies instead of being walked, where the samples are already a by-product?
**Caveats:** counts only, no timing; certificate cost is a cited receipt figure, not re-measured; move-structure build, toehold and trie-location costs uncharged (optimistic); held-out Wikidata only.
**Incidents:** none
**Utility:** 3 | Identifies lead 2's certificate exactly (the r-index samples), prices the route out under the frozen rule and names spelling as the binding term.
