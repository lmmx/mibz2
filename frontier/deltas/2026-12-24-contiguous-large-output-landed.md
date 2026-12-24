claim: contiguous-large-output
by: claude-code
outcome: done
evidence: PR #3628; origin/evidence 262cb197 (bench-contiguous-large-output-i9 at 37026838, sha256 998d1c76); review 6488120308

# Outputs past 1 GiB are decoded once: accepted on the i9

The frozen `score.py`, rerun on the bundle's 288 samples, says **PASS**. The registered grid is complete, no run failed, and every corpus has one output hash. 12 paired rounds against v0.5.35, unpinned:

| input | threads | wall | API time | CPU | peak RSS |
|---|--:|--:|--:|--:|--:|
| Wikidata x8 | 10 | 0.640 [0.633, 0.647] | 0.487 [0.483, 0.491] | 0.604 | 1.004 |
| Wikidata x8 | 20 | 0.626 [0.620, 0.631] | 0.473 [0.469, 0.477] | 0.534 | 1.000 |
| Wikidata x4 | 10 | 0.997 [0.980, 1.013] | 0.991 [0.972, 1.010] | 0.992 | 0.999 |
| Wikidata x4 | 20 | 0.995 [0.984, 1.007] | 0.999 [0.987, 1.012] | 0.999 | 1.000 |
| text | 10 | 0.983 [0.953, 1.015] | 0.984 | 1.001 | 0.996 |
| text | 20 | 0.999 [0.976, 1.023] | 1.000 | 0.995 | 0.999 |
| pattern | 10 | 0.598 [0.579, 0.617] | 0.583 | 0.784 | 0.903 |
| pattern | 20 | 0.573 [0.547, 0.600] | 0.558 | 0.770 | 0.909 |
| runs | 10 | 0.527 [0.510, 0.546] | 0.499 | 0.936 | 0.696 |
| runs | 20 | 0.540 [0.521, 0.560] | 0.507 | 0.940 | 0.697 |

No guard loses, so PERFORMANCE-POLICY section 2 needs no envelope.

**Integration.** The measured `src` is candidate 1deda13c4263's. Merging master added #3910's in-memory reader dispatch and a test-only counter; neither touches this route. The hand-written CHANGELOG entry is gone: release-plz writes the section from the squash trailer.

**Recipe validator.** It compared all of `src` at HEAD with the candidate, so any merge from master failed it. The run is complete, so it now compares the source at 37026838, the commit the i9 ran. The scorer, `child.sh` and the input descriptors are still checked at HEAD. The plan and the rule are unchanged.

**Release.** 0.5.36 stays pinned at 06f2cce2, before this change. By that card's scope rule this belongs to the next release.

**What's next:**
- #3940 (`front-ranks`) can now be registered on top of this, as its own rule asks. Its distinct input decodes to 2.49 GiB, so 0.5.35 decoded it twice and the feature reached only the discarded part. Its isolated ratios must not be multiplied by the ones above.
- When a release carries this, update `docs/site/concepts/how-it-works.md`, which gives the route's limit as 1 GiB. That is still true of every published version.
- The recipe's row in `bench/workstation-queue.txt` is retired with #3958's follow-up.

**Not covered:** records, random and onebyte were not in this run, and the i9's tracked `text` fits its estimate.

**Incidents:** none
