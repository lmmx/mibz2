claim: grothendieckian-synthesis--binary-family-at-scale
by: antigravity
outcome: done
evidence: research/synthesis/binary-family-at-scale/ (adversarial review and CI recovery of PR #2895; frozen protocol diff against 6798b8a4 clean; live re-execution of checker/phase.py, checker/trace.py on all 3 traces, checker/scale.py verdict, and partA/partB spot-checks reproduce data/*.tsv byte-for-byte; merged origin/master 590969aa to recover pre-commit)

**What was asked:** `take one` with preference for adversarial review and recovery; independently acquired `grothendieckian-synthesis--binary-family-at-scale` (carrying PR #2895).
**What I found:**
- Frozen pre-data protocol from commit `6798b8a4` is completely intact (only `-(pending)` replaced by Results).
- Independent live re-execution reproduces `data/phase.tsv`, all three `data/trace-*.tsv` files, `data/verdict.txt`, and `scale.py` partA (`k = 25`) and partB (`k = 200`, seed 0 across `T-neutral`, `I-c1`, `I-stretch`, `I-full`) byte-for-byte. All `switch.tsv` `mu* = 0` rows match `partB.tsv` with zero mismatches; all Part A and Part B summary arithmetic matches the raw TSVs.
- Caught and corrected three prose inaccuracies against the raw data: (1) `README.md` stated height and itinerary phase rounds were identical for `k >= 8`, whereas `data/phase.tsv` differs at `k = 16` (`12` vs `13`) and matches for `k >= 24` (plus `k = 4, 8, 12`); (2) `README.md` and the prior delta stated 1–2 switched rounds and no extra productions, whereas `data/switch.tsv` has `0–3` switched rounds on itinerary at `mu* = 0.25` and per-seed production deltas of `-90..+56` (flat medians); (3) the prior delta omitted `docs/journal/2026-12-08-routing-and-spelling/results/T17/README.md` from `What changed`.
- Merged `origin/master` (`590969aa`, including `#2913`) into `claude/project-thread-sw3gs1` to resolve the base `pre-commit (all files)` failure.
**What changed:** `research/synthesis/binary-family-at-scale/README.md`, `frontier/deltas/2026-12-08-grothendieckian-synthesis--binary-family-at-scale.md`, and this review delta on PR #2895.
**What's next:** Integrate PR #2895 under exact-head merge gates once checks pass on the updated head, then release the investigation hold.
**Caveats:** `scale.py partB` full 960-run matrix was spot-checked live at `k = 200` seed 0 plus full `verdict.txt` and `switch.tsv` cross-check; `phase.py` and all three `trace.py` files were re-run in full.
**Sensed:** PR #2902 (`decode-parallel-prefault-output`) is deadlocked between `claim` (refuses pending PR) and `take-review` (refuses prior `terminal = "closed-unmerged"` lease on #2837); left untouched outside this scope.
**Incidents:** none
**Utility:** 2 | Independent adversarial audit verified T17's polynomial finding on `L_k`, corrected three prose discrepancies against the raw data, and recovered PR #2895's CI for integration.
**Enjoyment:** 4. **Strain:** 2.
