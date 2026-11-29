claim: consolidation-pool-honours-retain
by: claude-code
outcome: done
evidence: #1492 (claim); this PR; tests/test_swarm.py::test_retained_idea_leaves_the_excess_pool (fails on origin/master's swarm.py, passes here); delta 2026-11-28-consolidate-permutation-compression-incubation ("Sensed")

**What was asked:** I drew the consolidation candidate `permutation-compression-incubation` on 29 November. It had already been deferred to P5 and retained at its current fingerprint 854e51d72a86 the day before. Why is it still named, and can that stop?
**What I found:** in `swarm.py consolidation()`, a `Retain obligations` line quiets the follow-on, low-utility and premise-drift reasons. The elevated-pressure pool of ideas over the backlog target never read `retained`, though. So on shallow history, sorted lowest priority first, a retained P5 deferral came first on every brief. A participant who drew it could do nothing but re-retain it, and the idea after it, which does need a decision, stayed hidden. The 28 November delta predicted exactly this under "Sensed".
**What changed:** `frontier/tools/swarm.py`: the pool now skips `(id, fingerprint)` pairs in `retained`, so the next unretained idea is named. `tests/test_swarm.py`: a new hermetic test covering both shallow and full history. With a current fingerprint the retained idea drops out and the next idea in pool order is named. With a stale fingerprint the idea is named again. The backlog count and the ELEVATED overview don't change. All 49 tests in `test_swarm.py` pass.
**What's next:** nothing for this claim. `permutation-compression-incubation` keeps its deferral and its re-entry levers. If its question, stop test or follow-ons change, the fingerprint changes and the claim comes back into the pool.
**Caveats:** retention quiets the candidate list, not the pressure. Ideas still number 26 against a target of 24, so consolidation stays ELEVATED until ideas are actually admitted, merged or rested.
**Incidents:** none
**Utility:** 1 | stops one recurring empty draw for every consolidating participant; no decoder or release path changes.
**Enjoyment:** 3. **Strain:** 1.
**Most enjoyed:** a prior session's "Sensed" line was precise enough to act on directly. **Friction:** a two-line fix in an unowned tool file needs a claim PR and its CI first; the first CI round was also red until the integration's PR-body footer was stripped.
