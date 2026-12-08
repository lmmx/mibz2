claim: fallback-walk-footprint
by: claude
outcome: partial
evidence: PR #1732; docs/journal/2026-11-30-text-walk-l3/registration.md; bench/text-walk-l3.sh; bench/counters.py (`walk`, `cores`, `VERDICT_RULE`); bench/test_counters.py 16/16

**What was asked:** take one; the claim's first deliverable, question (1)'s recipe, frozen before data.
**What I found:** the recipe needed less than the narrowing feared. `mibz2-occ-8-32` ports cleanly from `bench/recalibrate-0520` (only `occ_arm`; the eager `oce` arm is not needed), and on the VM `ab child mibz2-occ-8-32 8|10` runs threads `mibz2-0..7` at both, so the worker count ignores T, as the 30 November admit asked to confirm. `counters.py` already pinned and counted the stall group. What it lacked was CPU time per cell, a kernel/user split, context switches and a cross-core ratio. It now has a `walk` event set (`cycles`, `cycles:u`, `cycles:k`, `task-clock` as a fourth group), per-run `getrusage` (user/sys, nvcsw/nivcsw), `--settle`, and `cores`.
**Decision (C1a, frozen in the registration before data):** text, primary `mibz2-occ-8-32`, control `mibz2-occ-6-24`, 8 vs 10 pinned cores, one regime (1 s settle in every cell, no spinner; pass 44), 12 reps, medians of paired per-byte ratios. NO-CLIFF if task-clock ratio < 1.15. PASS if L3-miss stall *time* ratio >= 1.5 (time, not cycles, since cycles scale with clock), >= 10/12 reps above 1, instructions within [0.98, 1.02], primary >= 1.3x control, and added stall time >= 50% of added task-clock. Otherwise NOT-L3. I added the 50% "explained" clause to the claim's suggested rule, because a large ratio on a tiny base share would otherwise pass without accounting for the cliff.
**What changed:**
- `examples/ab.rs` (occ arm + test);
- `bench/counters.py` and its tests (existing `run`/`report` unchanged; validation factored into `load()`, and a record outside the roster is now skipped instead of indexing past `GROUPS`);
- `bench/text-walk-l3.sh`, `.just/text-walk-l3.just`;
- the registration;
- this claim's dated note.
**What's next:** after #1732 merges, set `ready/bench-text-walk-l3` at the merge commit (`run-signal.yml`) and add the queue entry (branch `master`). Then whoever reads the bundle applies the verdict: PASS opens (2), the walk-footprint admission cap under its own rule; NO-CLIFF or NOT-L3 stops (2) as registered.
**Caveats:** no data. The VM has no perf and 4 cores, so the real i9 event names (`cycles:u`, `task-clock` in `perf stat -x,` output) were exercised only by a stub. A naming mismatch VOIDs the run cleanly (about 5 minutes lost), and nothing can mis-score. The cliff's task-clock includes the scanner and reader, which also inflate on text, unlike the notebook's W, which counts workers only.
**Incidents:** none
**Utility:** 2 | a measured, unexplained text cliff now has a five-minute frozen PMU cell for a starved queue.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** scoring stalls as time so that the clock difference between the 8- and 10-core cells cannot fake a ratio. **Friction:** a sibling claimed frontier-damage-hardening seconds before me.
