claim: grothendieckian-synthesis--open-cache-deletion-contract
by: codex
outcome: done
evidence: research/synthesis/open-cache-deletion-contract/review.md; PR #2998

**Review:** independently reproduced the frozen #2998 JSON at 1e621ef02b4a1e155b8cf7f22bd5662dfa0d27c3 (167,961 deletion and 1,215 insertion cases); 4,096 seeded reordered, multi-core/set and added-access cases also pass. Added an explicit cold-initial-cache qualification without changing the original counts or verdict. Storage byte exactness, LRU miss accounting and physical latency remain separate.

**Current evidence:** read the journal through 14:10 at f5a6a26855acb0006303d4200a27974bb1fdd95b. The 13:39/13:55 observation screens and 14:10 static-catalogue cost keep T113 stopped within their measured scope. No universal instruction floor, i9 result, dense-table revival or active implementation follows from this integration.

**Validation:** original saved results reproduce byte for byte; frontier check and diff whitespace check pass. Exact-head integration gates apply to the review-only addition as well. The producer head's sole non-success was cancelled macOS x86_64 packaging with no steps; OPERATIONS.md explicitly permits that case. Decoder/packaging inputs are unchanged from producer head 1e621ef02b4a1e155b8cf7f22bd5662dfa0d27c3; any still-pending unaffected heavy jobs at the final head are not awaited under the same runbook.

**Next dependency:** existing plain Rust M2 K=4/K=8 instruction and overlap work, independently owned. Any future copy realization needs its own fully paid accounting and cost screen before physical qualification.
**Utility:** 2 — finished accounting evidence becomes reusable with current scope and a clarified initial-state premise.
**Incidents:** none.
