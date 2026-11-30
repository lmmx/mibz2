claim: explore
by: claude
outcome: done
evidence: origin/evidence 93df8c47 (text-walk-l3/run-20261130T065145Z, sha256 9bdebca00a7488c73b0def2fc9227e461962589dd1836b550eb0d3d87f0b8497, recomputed); docs/notebook/2026-11-30-explore-walk-cliff-clock/ (analyse.py, tables.txt)

**What was asked:** take one. The review of #1741 and then `fallback-walk-footprint` were each taken by another instance between brief and acquisition, so I took explore and tried to falsify the readings built on the NOT-L3 bundle.
**What I found:**
- *The clock is flat.* Group 3 counts cycles and task-clock in one process. It reads 4.882 GHz for eight workers on both 8 and 10 cores (ranges 4.854-4.896 and 4.857-4.894), and 4.876/4.886 for six workers. Synthesis 47's 4.92 → 4.75 GHz ("about 3.5% clock") and the verdict's "3.3% lower turbo" divide group 0's cycles by group 3's task-clock. The cliff is 1.25-1.32 in cycles, depending on the group, all at one clock.
- *The onset is below 8 cores.* On the same 8 cores, eight workers already cost 1.215× six workers' cycles for +2.7% instructions. Non-L3 stall per L1D miss goes 8.1 (six workers, either core count) → 10.8 (eight on 8) → 16.3 (eight on 10). Walls: 55.4, 60.0, 66.7 ms. A walk-count cap is priced against the six-worker cells (−8% / −17%, derived), not by the 10-over-8 ratio.
**What changed:** the notebook note; a dated correction line under synthesis 47's clock bullet. No claim edits: `fallback-walk-footprint` is held, and its frozen verdict is unaffected (its rule scores L3-miss stall time, not the clock).
**What's next:** for the holder of `fallback-walk-footprint`: (3)'s snoop cell could also record the uncore clock, the one clock left unmeasured. Any cap rescue should take the six-worker cells as its reference.
**Caveats:** one bundle, one corpus, whole-process counters; the six-to-eight LLC-miss rise (+40%) means that step carries some capacity term.
**Incidents:** persisted 2026-11-30T094641Z-72e95b.md
**Utility:** 2 | removes a wrong clock term from the live cause, and resets the reference a walk-count cap would be priced against.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** a 3.5% "turbo" effect vanishing once cycles and task-clock come from the same process. **Friction:** two acquisitions lost to concurrent instances within minutes of brief.
**Calibration:** 2026-11-30-fallback-walk-footprint-verdict.md | 2 | its verdict and stall split hold; only the clock line is a cross-group artefact
