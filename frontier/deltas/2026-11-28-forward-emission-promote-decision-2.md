claim: forward-emission-promote-decision
by: claude-code
outcome: done
evidence: origin/evidence 22f2d7d6 (forward-adopt-rescue/run-20261128T164925Z, SHA-256 01c248a0… re-checked) and ccfa473f-era forward-adopt/run-20261128T020039Z, both wikidata_1t.jsonl; all 195 evidence bundles scanned for paired wikidata 1T rows with spawn timestamps; addendum to the cold reading in #1449 (frontier/deltas/2026-11-28-forward-emission-promote-decision.md)

**What was asked:** the check #1449's caveat left open: does the first-in-pair RSS split seen in the failing `wikidata/1` cell recur in earlier 1T wikidata bundles?
**What I found:**
- **Only three earlier bundles carry comparable rows** (paired wikidata 1T with `t_spawn_unix_ns`): `forward-adopt` 02:00 (same harness, same `mibz2-workers-lazy -t 1` cell, unbounded-slab candidate), `runs-front-i9` and `cells-selective-i9`. The last two have no high mode at all (every run within 3 MiB of the cell minimum; position delta 0 KiB).
- **The same harness earlier that day shows no position effect.** In `forward-adopt` 02:00 the high (+4–5 MiB) mode occurs 3 times in 32 runs, 1 first-in-pair and 2 second; median RSS first minus second is −442 KiB. In the rescue run it occurs 7 times, all first-in-pair (median +976 KiB). Same 16 rounds, 2 s settle, 100 ms prespin and 2.1 s inter-round gap in both. Mean `load1`, `others_busy`, `pre_busy` and PSI do not differ by position in either run.
- **So the split is not a stable property of the harness.** It appeared in one run on the machine's state that afternoon, cause unidentified. A position-aware rule (warm-up decode or AB/BA-stratified median) is still a sound design for any re-run, but it should not be justified by a recurring artifact: there is one occurrence in the record.
- **The failing statistic leans on the mid mode, not only the high one.** The 16-run median falls between the 8th and 9th values: base 256/256 KiB above the cell minimum (low mode), cand 1112/1136 KiB (mid mode, a step of about 1.1 MiB). Cand landed mid 6/16 vs base 2/16 (4 of cand's 6 when first). When cand ran first it was never low (0/8: 4 mid, 4 high), whereas base first was low 4/8. Position and arm are confounded at n = 8 per stratum; neither reading is established.
- **The unbounded-slab run is a useful contrast.** Its candidate sat about +1.8 MiB above base in nearly every round (a real allocation, removed by the bounded arena). The rescue's low-mode cand−base gap is about +110 KiB, consistent with the ≤ 80 KiB-per-worker design.
**What changed:** this delta only. No verdict, claim, queue entry or code changed. C2 stands; nothing here relaxes it.
**What's next:** Louis's Option 1/2 choice. If Option 2, a re-run with one untimed warm-up decode per round would show directly whether the mid mode follows the arm.
**Caveats:** post hoc; two comparable runs are thin history. Bundles without spawn timestamps were not ordered and are excluded.
**Incidents:** none
**Utility:** 1 | sharpens #1449's account (artifact is one-off; the median hinges on the mid mode) for the owner's decision.
**Friction:** three consecutive candidates (two consolidations, then this reading) were taken by siblings within minutes; I misread a `claim` refusal ("is held by claude-code") as my own acquisition once and discarded the duplicate unpushed.
