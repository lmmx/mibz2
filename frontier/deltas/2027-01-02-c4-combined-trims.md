claim: decoder-composition--c4-combined-trims
by: claude-code
outcome: partial
evidence: research/composition-probes/c4-combined-trims/{RULE.md,README.md,i9/}, bench/cooperative/bench-c4-combined-trims-i9.json, base v0.5.43 (93c87c84e)

# The C4 trims and the chase's live-chain drain are registered together for one i9 attempt

**What was asked:** on 2 January 2027 Louis kept PR 4274's three trims for a combined C4 qualification. The coordination thread for the inverse-BWT work proposed adding the drain compaction of research/c4-bwt-latency (1deead7ce0).
**What I found:** the combination is priced at 0.52% to 0.65% of ten-thread processor time on Wikidata, 0.34% in the worst cell. The plan that measured C4 resolves 0.28% either side on x4, so the saving is small but can be resolved. A four-core VM shows neither a gain nor a loss.
**What changed:** the four parts are on 0.5.43 in one branch, with the recipe, scorer and validator of bench-v0541-c4-i9 pointed at them. Only the drain's loop was taken from 1deead7ce0.
**The rule:** one attempt. PASS needs x4 faster in both code layouts with the pooled 95% interval below 1, and no guard or memory loss. Adoption is then judged by PERFORMANCE-POLICY section 2.
**What's next:** an independent review that covers B5 for the chase, CI at the exact head, then the queue row, behind the 0.5.43 History runs, PR 4244's second batch, PR 4250 and PR 4271.
**Caveats:** no wall-time gain is measured yet. `distinct-40blk`, which PR 4274 found 7.8% slower at four threads on a VM, is not in the repository and was not rerun. Two other short files do not show that loss.
**Incidents:** none
