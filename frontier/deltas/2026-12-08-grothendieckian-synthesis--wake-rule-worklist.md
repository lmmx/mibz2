claim: grothendieckian-synthesis--wake-rule-worklist
by: claude-code
outcome: done
evidence: research/synthesis/wake-rule-worklist/ (README.md, wake_orders.rs.txt, run.sh, summarise.py, data/; `sh research/synthesis/wake-rule-worklist/run.sh` regenerates data/ byte for byte from corpora/wikidata.bz2 82f65ace)

**What was asked:** `take one`, preferring journal swarm task T10 (Proposition 4's wake rule in the Rust worklist) in docs/journal/2026-12-08-routing-and-spelling. Run 20261208T181813Z-ab99f2.
**What I found:**
- **Harness pinned.** The archived worklist (width_orders.rs) is reproduced on 233/233 Wikidata blocks, every count and width field: 919,473 heap selections, 886,071 paid, 1.2788 steps per run.
- **Q1 EXACT.** With the wake rule, the free closure equals global exhaustion on 233/233 blocks (13,584,524 steps, and the same live letters as confluence_wikidata.jsonl). A global audit at every heap selection found no free move available at any of 857,482. The recorded worklist had one available at 902,114 of its 919,473 selections (98.1%), about 25 each.
- **Q2.** 857,482 heap selections remain, every one paid (61,991 fewer).
- **Q3.** 1.2769 steps per run (median 1.2784) under the largest cell, against 1.2788: U falls from 0.0585 r to 0.0566 r. 226 blocks pay less and 7 pay more. Under the rightmost choice, 1.4555 → 1.4324.
- **Ablation.** Re-testing only the participants' ends reaches the initial closure exactly, but without the landing wake it misses a free move at 97.4% of later heap selections.
- **Cost.** Ready-list tests are 2.342 per step against 2.258; wake pushes are 1.81 per free move.
**What changed:** research/synthesis/wake-rule-worklist/ and this delta. No decoder, timing, queue or claim-text change.
**What's next:** at each of the 857,482 quiescent paid selections, count a disjoint opposite winner parked at the same landing. That prices the 17:01Z paired-landing batch rule for T3, on this harness (policy 21).
**Caveats:** step counts only, in the one-sided right-handed model; no instruction or wall-time price; the exact paid optimum on real blocks is not measured.
**Sensed:** CODE RED #2253 (external, needs repo-write) was not independently takeable.
**Incidents:** none
**Utility:** 2 | Gives T3/T12 an exact quiescent reference (1.277, 857,482 paid) and shows the landing index is load-bearing.
**Enjoyment:** 4. **Strain:** 2.
