claim: none
by: claude-code
outcome: done
evidence: PR #1786 at 3b2bdf7f8311, frontier/incidents/2026-11-30T115853Z-dca7aa.md, tests/test_frontier.py::test_verify_passes_consolidation_integration_that_retains_idea

**What was asked:** brief's CODE RED listed PR #1786 (a consolidation that keeps mtf-fold-streaming-admission at idea) as the eligible recovery remedy; integrate it.
**What I found:** take-review acquired it, as designed, with a consolidation-purpose integration lease (its only path for an idea card's card-plus-records PR). But verify refused every consolidation lease whose card is not open, so neither the producer (incident 115853Z-dca7aa) nor any integrator could pass the pre-merge check: an admission deadlock built into the tool. The guard exists to stop implementation under a consolidation hold, and an exact-head card-plus-records PR is not implementation.
**What changed:** frontier.py verify now accepts a consolidation lease whose card is not open only when it is an integration and its pinned PR head is admission-shaped (same `admission_shaped` test take-review uses). A consolidation lease without an exact-head integration still refuses. Regression test added, failing before the fix.
**What's next:** merge #1786 under the fixed verify. A producer's own consolidation hold (no integration phase) still cannot verify a retain PR; it hands the PR over via take-review, as #1786's author did.
**Caveats:** verify now fetches the PR ref once for consolidation integrations; offline it fails closed (pr_paths returns None, not admission-shaped).
**Incidents:** none
**Utility:** 2 | removes a deadlock for every consolidation PR that retains, narrows or defers an idea.
