claim: low-thread-open-unification
by: claude-code
outcome: partial
evidence: PR #4028, which continues PR #3402 at 395fb191 and its review 6496408710; candidate 1cbaeb3867bad7ee9fe40c18d03429d5beb7a5f0 on master 371555799c7d587f57388020af37941104d6e313; [registration](../../research/low-thread-worker-only-adopt/ADOPTION.md)

**What was asked:** finish #3402, which moves BzReader::parallel's two and three workers to the Open kernel, by making the corrections its independent review asked for.

**What changed:**
- **Pins.** The change sits on master's 0.5.36 decoder as one commit with its `src/` diff unaltered. The recipe, launcher and registration name that pair.
- **Inputs.** Wikidata x4 and 1,200 distinct Wikidata blocks join at 2 and 3 threads. A loss beyond noise on either stops the change. A gain on either is reported and counts for nothing, so Wikidata x1 still has to supply the PASS.
- **Two faults the reviews had not named.** `ab run` first asks each launcher to accept its arm, and this launcher refused, so the queued run would have ended before measuring. The recipe also had no `validate-` dry run, which admission requires. Both are fixed.

**Checks here (4-CPU VM, not adoption evidence):**
- The dry run passes, and the recipe ran end to end through its own measuring code: one warmup and three rounds of all 14 cells. x4 and distinct hash as libbzip2's output does.
- Three rounds are too few to score. Point ratios on the three Wikidata inputs were 0.50 to 0.58, text 0.96 and 0.97.
- 23 scorer tests pass. The library suite passes at the re-pinned source: 329 passed, 7 ignored.
- The time budget rises from 1200 to 1800 s for the added inputs; the registration gives the estimate.

**What's next:** an exact-head review of the changed parts, the requested checks at that head, then the i9 row behind the runs already queued. Merge only on the registered PASS.

**Caveats:** #3994 and #3923 are measured separately and none of their gain is counted here. Release scaling's one-thread cell runs BzReader::new, which this does not reach.

**Incidents:** none
