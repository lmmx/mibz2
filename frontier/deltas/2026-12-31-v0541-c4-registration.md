claim: explore--v0541-10gbs-fresh-whole
by: claude-code
outcome: partial
evidence: research/v0541-10gbs/{FORECASTS.md,RESULTS.md,HANDOFF.md,patches/,i9/,results/code-review.md}, bench/cooperative/bench-v0541-c4-i9.json (registration ddc7eb7e922b), base d2afe93a, candidate fbe15cbe

# C4 is registered for one i9 attempt against 0.5.41

**What was asked:** on 30 December 2026 Louis directed that C4 (research/v0541-10gbs-fresh-whole at 05c89112) go through independent review and one i9 qualification, and into a release if the result warrants it under the performance policy.
**What I found:** the code review found no unsound access or wrong output. It corrected two lint failures without changing the machine code, and added the tests B5 asks for (research/v0541-10gbs/results/code-review.md).
**What changed:** the arms, patch, inputs, rounds and verdict rule are those of 05c89112. Before any data the scorer gained the final-evidence check, a machine-code comparison, and a report of the stricter rule frozen first in FORECASTS.md section 5.3. The plan names its investigation in the form the queue needs.
**The rule:** one attempt. PASS needs Wikidata x4 faster in both code layouts with the pooled 95% interval below 1, and no guard or memory loss. LOSS goes to Louis; STOP ends C4 on 0.5.41 with no retry. Adoption is then judged by PERFORMANCE-POLICY section 2, not by the forecast's larger margins.
**What's next:** independent review and CI at the exact head, the queue row, then the read-back, whatever it says.
**Caveats:** no physical result yet. C3a and C3b were rejected and are not run. The DRAM counters that FORECASTS.md also asked for are not in this recipe.
**Incidents:** none
