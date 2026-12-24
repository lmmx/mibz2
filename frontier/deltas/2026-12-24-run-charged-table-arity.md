claim: decoder-composition--run-charged-table-arity
by: claude-code
outcome: done
evidence: research/composition-probes/run-charged-table-arity/ (CONTRACT.md frozen at 8c596f97 before held-out timing; port/production.patch; results/), base 1ac3b810

**What was asked:** can a table choice made only from the block header speed up difficult codebooks and mixed real files, with no loss on Wikidata?
**What I found:** STOP for adoption. Pricing arity from the code lengths and selector runs is worth 1 to 3% of the scan. Finding a one-symbol table's code length by two comparisons, instead of waiting for the root load, takes held-out scan CPU to 0.80 on `resources.pak`, 0.78 on random bytes (0.89 in JCC-32B) and 0.89 to 0.90 on MRI volumes. Real libraries, fonts and photos gain 0 to 4%. The frozen whole-decode guard failed: Wikidata 1.024 at one thread and text 1.017 at four (limit 1.010, intervals 3 to 6% either side). Whole decode of `pak` and random reads 0.96 to 0.99.
**What changed:** the probe, its results and a production patch, and one `frontier/dead-ends.tsv` row. No `src/`, queue or release change.
**What's next:** nothing is queued. Every Wikidata and text symbol keeps the packed table, so the policy's primary-gain clause cannot pass. Reopen only if binary or compressed payloads become a target, with an i9 run of the patch.
**Handoff:** [#3991](https://github.com/lmmx/mibz2/pull/3991) is left open for anyone to integrate, by owner instruction not to wait for CI. The research is finished; only the merge remains. At `ee53a9b9` the gate refused only because `frontier.yml/check` was still running and `test.yml` had changed on master, so this head merges master again and asks for the checks once. Two earlier `check` failures had one cause, now fixed: the PR body did not open with its `Claim:` line. Next action: `coord.py checks --pr 3991 --sha <head>`; if it exits 0, squash-merge with that expected head. If master moves `dead-ends.tsv` again, keep both sides' rows.
**Caveats:** one shared VM, no counters, no i9. The guard failure is within noise and the other build reads Wikidata at 0.968 but text at 1.021, and the rule was frozen on medians. Miri was not run on the patch.
**Incidents:** none
