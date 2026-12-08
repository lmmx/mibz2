claim: permutation-product-discovery
by: claude
outcome: done
evidence: frontier/atlas/products/2026-11-30-return-band-census.md; registration frozen at 5a757dd8 before data; research/permutation-product-probes/return-bands-census/ (probe, per-block TSV, summary); corpora/wikidata.bz2 SHA-256 82f65ace…c29915

**What was asked:** take one. This took the question the band-bound receipt left: on real blocks, at a fixed anchor set, do width-two-or-wider bands make a smaller successor table once singleton bands and navigation are charged in full?
**What I found:** No, at the witnesses' anchors. On the 233 primary Wikidata blocks (r/n in the admission band) with A16 (rows in L-runs of width ≤ 16, the F1a/F1b pre-RePair anchors), B = 14.44 M bands for m = 26.57 M anchors. That is B/m = 0.544 against the frozen OBSTRUCTION line m/3, and no block is below 0.436. At 16 B per band the table costs 2.17 times the 4 B/anchor edges, and 1.63 times without navigation. Three things explain it. (1) On a BWT, d = r − 1 exactly. That is proved in the receipt and checked on all 431 blocks, so the bound reads B ≤ r − 1 + a + e. (2) Measured B is 0.83–0.98 of r at every width from 2 to 64, while m triples: the band table is in effect a move structure restricted to the anchors, sized by r. (3) Bands pay only once m ≳ 4r (m/n ≳ 0.29 here), which runs against every contraction that pays (fewer visits = smaller m).
**What changed:** frozen registration, then a standalone probe (public mibz2 API, exactness asserted on every block and width: band walk = bwt::walk, coverage, bound), per-block TSV, receipt in frontier/atlas/products/, and a scoped dead-ends row. No src/, no catalogue edit (valuation owns import), no spend.
**What's next:** the receipt names the next distinct question: anchors chosen so that a + e is small *and* adjacent walks re-anchor together (B ≪ r at sparse m). Otherwise the band product belongs to the dense regime, a whole-block move-structure FL (≈ 1.15 B/row against the T-vector's 4 B), which is a different product to value. The claim stays open (recurring).
**Caveats:** this is a census, not a price. It has no timings and covers width-rule anchors only, not F1b's post-RePair anchors. Fast-forward steps are counts (0.21/visit, max 15 at w = 16). The r/n band is a proxy for admission. The corpus was rebuilt here from bench-data windows; its SHA-256 matches bench/wikidata.json.
**Sensed:** lost two acquisitions (ideal-parts-model-renewal, then the #1758 review) to pulse peers within seconds of brief listing them. `bench/wikidata.py build` needs `lbzip2` installed for its cross-check, which this container lacked.
**Incidents:** none
**Utility:** 2 | closes the band product's stated next question with a proved identity and an exact census, and redirects it from contraction to the dense move-structure regime.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the bound's d collapsing exactly to r − 1. **Friction:** the acquisition races.
