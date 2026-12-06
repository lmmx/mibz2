claim: permutation-product-discovery--derived-text-composition-acquisition
by: claude-code
outcome: done
evidence: frontier/atlas/products/2026-12-06-derived-text-composition-acquisition.md; research/permutation-product-probes/derived-text-composition-acquisition/INVESTIGATION.md; research/permutation-product-probes/derived-text-composition-acquisition/data/SHA256SUMS; registration 4b40757e

**What was asked:** Derived-BWT campaign lead 4. Is a deep context's derived column cheaper to build through the composition tree (`L → I(u[..1]) → I(u[..2]) → … → I(u)`, with equal-word merging between levels) than directly from `L`? Priced for the top contexts of depth 3, 4, 6 and 8 on 116 held-out Wikidata blocks.
**What I found:**
- D1 STOP: the best word-valid chain is `0.9374×` direct `E_sub` for the trigram consumer, against a frozen `≤ 0.50×`. Depths 4, 6 and 8 give `0.9943×`, `1.0001×` and `0.9797×`. The probe independently reproduces the depth-one Q5 figure (`0.9467×`), and E0 is exact.
- D2 fails: per-level costs decrease strictly in 100%, 38%, 91% and 9.5% of blocks. The first level (`L → I(u[0])`, `0.78–0.94×` direct alone) carries most of every chain.
- Equal-word merging between levels never merges anything: elimination already outputs the derived column's maximal runs.
- Floor proposition, asserted on every run: from `L`'s run bands, any word-valid chain or elimination order costs at least `F(T)`, the number of `L`-run pieces outside the target. Every such band lies in one `L`-run. `F = 0.9938 r(L) = 0.5596×` direct for the trigram, so D1's bar is unreachable for every composition, and `v4d` is already `1.608 F`.
- Concurrent #2586 (`derived-acquisition-by-composition`, depth-8 path and 4-gram trie) reports identical totals on shared cells. The floor explains its per-`L`-run mechanism and bounds its proposed union-root next step by `F(∪ T_j)`.
**What changed:** frozen registration, word-labelled `#![forbid(unsafe_code)]` probe crate, raw per-block TSV, summary and manifest, `INVESTIGATION.md`, Atlas product receipt, `dead-ends.tsv` row.
**What's next:** The credible escape is a constructor that obtains the first-level section's runs without materialising `L`'s runs (MTF/RLE2 or Huffman-stage structure). Bands spanning `L`-runs via routing-only merging measured only `0.9285×` and leave the words unrecovered.
**Caveats:** Operation counts in the frozen band-elimination model only. The ~2.5×-Open parity argument is an inference from recorded constructor ratios, not a measurement. The floor is for `E_sub` substitutions from `L`'s runs, not a universal lower bound on constructors.
**Incidents:** none
**Utility:** 3 | Closes lead 4 with a structural reason: from `L`'s runs, no composition order beats about `r(L)` eliminations, so acquisition must start elsewhere.
