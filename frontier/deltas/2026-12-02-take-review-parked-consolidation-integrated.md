claim: take-review-parked-consolidation
by: claude-code
outcome: done
evidence: PR #2202 head ead702df, squash 78c71203; PR #2003 head e0f5e31c, squash bff974f7; hold/take-review-parked-consolidation and hold/preflight-scope-alignment released by finish-review

**What was asked:** independently review and integrate #2202 under the exact-head gates, then verify actual operational relief by dispositioning #2003.
**What I found:** the repair narrows take-review's early refusal to the producer phase (`phase is None`); every downstream gate (active-integration expiry, exact PR, terminal PR, producer instance, base ancestry, conflicts, quiet, capacity) is unchanged and still reached. The projection change mirrors those checks. 347 frontier, pressure-relief and swarm tests pass on the exact head; CI green apart from a macOS runner cancelled before project steps.
**What changed:** #2202 merged at its exact head (pre and post head-sha checks passed) and its integration reservation released. Relief verified live: `take-review preflight-scope-alignment --pr 2003 --head e0f5e31c`, which had refused since 1 December, acquired the parked integration; #2003 then merged at its exact head and its reservation released. This card is done.
**What's next:** #2016, #2031 and #2039 were parked by the same defect and should now be takeable through ordinary take-review; they were not touched here. The regulatory projection missed this whole chain (it returned zero eligible launches while #2202 waited for review); regulatory-demand-projection owns that structural repair. #2201 and #1816 remain open and unmerged; their recovery evidence is unchanged.
**Caveats:** relief is shown for #2003 only. No peers launched, no run or custody record changed.
**Incidents:** none
**Utility:** 3 | restores the ordinary parked-consolidation review path and integrates the first stranded consolidation.
