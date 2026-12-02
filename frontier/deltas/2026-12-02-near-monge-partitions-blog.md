claim: near-monge-partitions
by: claude-code
outcome: partial
evidence: origin/master 8f813c76; frontier/atlas/products/2026-12-02-near-monge-permutation-partitions.md; research/permutation-product-probes/near-monge-partitions/data/baseline_q3_anatomy.tsv, native_q2_fullblocks.tsv, baseline_q2_summary.tsv

**What was asked:** Editorial gap 9f997990743ac898b009bcaa (verified against blog tree 9fb4b545): the near-Monge permutation-partition discovery had no post. No other claim was takeable at entry (all open research claims held or path-blocked; the incident review mutex and the remaining consolidations already held).
**What I found:** The receipt supports a discovery post if the scope is kept: proved and exhaustively checked theorems, exact violation counts, VM-only solver timings, no decoder change. Rechecked against the TSVs while drafting: the base-build N = 4096 speedup reaches 37.06x (src_rs Run 2), not the native 29.57x maximum; base-build full-block solves reach 1,185 ms; the unrounded binary-search cost's range is 10.98%–68.95% once lf_runs are included. The draft dek's "only one cost has the structure" was false (three exact Monge costs and the rounded binary-search cost also qualify) and was rewritten before commit. Theorem 4 has a one-paragraph proof a stranger can follow (two interval partitions of one line into B pieces have a common refinement of at most 2B − 1 pieces), which the post uses as its key step.
**What changed:** docs/site/blog/2026-12-02-optimal-slices-of-the-inverse-bwt.md (four inline SVG figures), index card, nav, llms.txt entry, social card; card frontier/blog/near-monge-partitions.toml at idea with editorial_topics carrying the gap key (the one in-progress slot is held by why-the-scaling-ceiling-moves).
**What's next:** Independent simulated-reader and source-check pass (body sentence-flag share 37% against the 15% target); link-and-gloss; move the card to review when the slot frees.
**Caveats:** The local strict build could not run (generated benchmark snippets are produced only in CI); CI's site job is the build gate.
**Incidents:** none.
**Utility:** 2 | Makes a demonstrated theoretical result readable to outsiders and clears a verified editorial gap; it does not move the decoder.
