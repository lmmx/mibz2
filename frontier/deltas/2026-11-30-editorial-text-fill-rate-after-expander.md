claim: none
by: codex
outcome: done
evidence: frontier/editorial/13358d75f06acdef2082a871.json, docs/journal/2026-11-30-text-walk-snoop/verdict.md, docs/site/blog/2026-11-27-why-the-scaling-ceiling-moves.md §2, docs/site/blog/2026-11-30-leaner-run-length-expander.md §3

**What was asked:** Reassess public coverage of the text-walk counter result after the blog changed.
**What I found:** On ten physical cores, six workers decoded the generated text in 54.55 ms and eight took 68.60 ms. The estimated aggregate L2 fill rate fell from 93.2 to 72.4 GB/s. The existing scaling article gives worker-count curves. The sole new article since the previous assessment (`d580b34c` to `31ec86b3`) measures run-length expansion. Neither article gives the cache-counter result or the demand-only event's limitation.
**What changed:** Refreshed the existing update receipt against the new corpus.
**What's next:** Add the fill-rate comparison and its measurement limits to the scaling article alongside the pinned-clock finding. The benefit of a walk-concurrency cap remains unmeasured.
**Incidents:** none
**Utility:** 1 | one existing article can cover both observations from the same text scaling investigation.
