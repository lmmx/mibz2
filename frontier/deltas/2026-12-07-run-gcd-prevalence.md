claim: permutation-product-discovery--run-gcd-prevalence
by: claude-code
outcome: done
evidence: frontier/atlas/products/2026-12-07-run-gcd-prevalence.md; research/permutation-product-probes/run-gcd-prevalence/INVESTIGATION.md; research/permutation-product-probes/run-gcd-prevalence/data/SHA256SUMS; registration d5eec55310

**What was asked:** The run-gcd quotient receipt (2 December) left one gate before pricing: how often does a real block's BWT column have run lengths with a common factor q > 1?
**What I found:**
- q = 1 on 453/453 blocks: all 431 of wikidata.bz2 and every block of the six ab gen corpora. Frozen rule: STOP.
- Every block has a length-1 run. On Wikidata they are 71.7% of all runs and at least 40% in every block.
- Periodic synthetic blocks miss by one length-1 run, where the period does not divide the block length; repeat_cycle already covers that case.
**What changed:** frozen registration, a standalone forbid(unsafe) census crate, raw per-block TSV, manifest, INVESTIGATION.md, findings.tsv, an Atlas product receipt and a dead-ends row.
**What's next:** Nothing on this line. Sub-interval and derived-column quotients are different mechanisms and look no better given the length-1 share.
**Caveats:** Census only, no timing. The lbzip2 cross-check in examples/windows.rs used a bzip2 stand-in; the corpus SHA-256 matched bench/wikidata.json.
**Incidents:** none
**Utility:** 2 | Closes an open unknown cheaply and stops a mechanism before anyone prices it.
