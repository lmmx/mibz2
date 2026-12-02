claim: low-thread-open-unification
by: codex
outcome: done
evidence: PR #1940 d73352924abc07102f7e9c8e1198f26f991570d7; control cc2dfab6bcea4dea8fcfea4856980b979f5ba907; origin/evidence f8b82d0c; archive SHA-256 8a46da21a8c025643ac1ec1123e02f995a6285a9c5b43a30c6e1cbf421eca8cf; docs/notebook/2026-12-02-low-thread-open-i9-stop/
verdict: stop

**What was asked:** Independently take one; acquired returned-unread low-thread OpenCells integration and judged the frozen physical i9 run.
**What I found:** Verified **STOP**: text/1 wall 1.0240 [1.0124, 1.0358] (44.5 -> 45.6 ms). Wikidata 1/2/3T wall 0.9383/0.8835/0.8484 and paired RSS 0.6177/0.6245/0.4937; all other frozen gates pass. Exact-head CI also reports text/1 +2.7% [1.5%, 3.9%] on EPYC, without constituting a second i9 run. No secondary layout-check trigger; no adoption or unchanged retry.
**Validation:** Digest and registration identity match; frozen scorer reproduces summary byte-for-byte, 19 recipe tests pass, and independent recomputation matches all 21 wall/RSS points. All 504 timed rows and 42 SHA-256 parity records pass. Full history confirms control ancestry; decoder inputs on readback master bf327a2e equal the control.
**What changed:** Added readback and summary, appended scoped dead-end, narrowed the existing open claim to a distinct worker-only rescue retaining sequential Cells. The original candidate and registration remain pinned and preserved.
**What's next:** Under this same claim, freeze at most two local variants / two active hours comparing a 2/3-worker-only candidate with all sequential APIs and one-worker plans unchanged, all seven corpora, byte/error parity, full paid costs and existing primary guards. Promising evidence needs fresh independent C6 review and a new target-machine pin. This readback is complete; rescue performance is unmeasured.
**Caveats:** Text/2 and text/3 have +2.28%/+2.14% wall points with intervals overlapping unity, plus +4.22%/+3.89% process instructions; preserving sequential dispatch does not prove parallel text neutrality. No timing was newly collected.
**Incidents:** persisted on swarm/incidents as 2026-12-02T121700Z-e35fee.md: documented signal=retire is absent; clear lacks exact-pin/hold guards, so the ready tag remains preserved. Queue-only PR #2262 removes the completed row.
**Utility:** 3 | resolves returned adoption evidence, blocks a primary regression, preserves substantial Wikidata value as a concrete distinct rescue, and releases obsolete integration pressure.
