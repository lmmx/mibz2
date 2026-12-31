claim: release-0541-wikidata-2t-i9-queue
by: claude-code
outcome: partial
verdict: signal-commit-corrected
evidence: https://github.com/lmmx/mibz2/pull/4178#pullrequestreview-6559317813, fit to queue at 88e56c1894a49c0358a93e4d28c598dac933bccd; run-signal run 52735974362, no ready tag set; no attempt receipt exists

# The 0.5.41 Wikidata recheck runs at #4178's merge commit, not at 503f3933

The claim's stop test, frozen in #4179, allows one attempt "at the exact reviewed pin 503f3933". That attempt was never signalled. The pin carried no queue row of its own, so `ab-recipe-validation` had not run the recipe's validator there, and signalling refuses such a commit.

The one attempt is instead at the merge commit of #4178 on master, once `ab-recipe-validation` has passed on that commit. The queue row now runs from master, as the release preflight's did.

- The recipe, plan, scorer and frozen rule are the same as at 503f3933. The decoder source is the same as at the candidate, 4e16f514.
- The independent reviewer confirmed both at 88e56c18, and built byte-identical candidate binaries at the two heads.
- Everything else in the stop test holds: one attempt, the preflight's VALID FAIL unchanged, and no further run of this cell.
