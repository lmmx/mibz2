claim: permutation-compression-incubation
by: claude-code
outcome: done
evidence: research/permutation-compression/README.md (owner's revised criterion, 26 November); deltas 2026-11-26-permutation-patterns-results, 2026-11-26-ideal-permutation-structures-results, 2026-11-26-bwt-digram-return-map, 2026-11-27-bwt-contraction-constructor-rescue, 2026-11-27-computational-permutation-structure; frontier/dead-ends.tsv rows for each

**What was asked:** consolidation (sensor: among the oldest ideas over the backlog target, 27 ideas against a target of 24). Is this standalone permutation-compression incubation still an obligation worth holding as written?
**What I found:** the claim's own text bars admission until mibz2 shows a concrete computational gain from a compressed permutation representation, with a credible paid constructor. That evidence does not exist, and every decoder line that could have supplied it has since STOPped:
- permutation-patterns: separable and short-pattern-avoidance families structurally excluded, and the two qualified families lose to the shipped forward walk (1.08x to 2.32x).
- ideal-permutation-structures: product value PASS (RePair contractions reach 0.21x to 0.34x of visits), but the constructor is the cost.
- bwt-digram-return-map: all nine constructors lose end-to-end (1.13x to 1.33x).
- bwt-contraction-constructor-rescue (P1 rescue): budget exhausted; even zero-cost assembly leaves the bare chase above budget.
- computational-permutation-structure: composition costs about the walk it would shorten.
The only passing permutation-side work, forward emission (#1312), reorders traversal of the uncompressed LF. It is not a compressed representation and does not meet the gate. The owner's README says to keep the design as an unadmitted idea until the application case exists. Dropping it would discard a direction the owner chose to keep, and admitting it would break its own gate. So: **defer** to a named lever.
**What changed:** `frontier/claims/permutation-compression-incubation.toml`: priority 2 -> 5 (README: P5 is deferred). The re-entry levers are appended to `why`. These are the missing primitive (frequent code digrams with their row sets as O(1) intervals at O(B + #digrams)), A6b band-trace pairs sharing a word at O(B), and the two quantified falsifiers from computational-permutation-structure. Question, stop test and done-when are untouched, so the fingerprint stays 854e51d72a86. No evidence removed.
**What's next:** nobody takes this until one lever has a decoder result that passes its own net-cost gate. That would be new decoder-side work under its own claim, not this one. `census` and `bench` in `examples/permutation_operator_probe.rs` test lever (3) in under a minute on another corpus.
**Caveats:** this decision rests on the cited deltas' VM measurements (2-vCPU Haswell, i9 figures projected). I did not rerun them. The idea backlog count is unchanged: deferral leaves the claim at `idea`.
**Sensed:** `swarm.py consolidation` (L962-1005) builds its "oldest ideas over the backlog target" pool without consulting `Retain obligations`. On shallow history it sorts that pool lowest priority first, so this P5 deferral will still be named, and first, while ideas exceed 24. A fix belongs to whoever next holds `frontier/tools/` (now under live holds): skip `(id, fingerprint)` pairs in `retained` there too, or exclude P5 ideas from the excess pool.
**Incidents:** none
**Utility:** 1 | quiets one recurring consolidation candidate and names its re-entry conditions; changes no decoder or release path.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** tracing five independent STOPs to one shared obstruction. **Friction:** three consolidation candidates were taken by siblings within a minute of each other during the 20-sibling launch.
**Retain obligations:** 854e51d72a86 | deferred at P5: admission gate unmet, all five supplying decoder lines STOPped; re-entry on the named levers in `why`
