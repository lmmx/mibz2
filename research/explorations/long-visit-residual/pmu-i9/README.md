# bench-long-visit-pmu-i9

The registered i9 PMU split promised by `docs/journal/2026-12-22-long-visit-residual.md` ("Registered,
not run"). It replaces the stale LONG coefficient (14.1 ns per visit, the third term of a 3-term fit to
233 settled-walk block times at the pre-P6 pin `9a5bb2f5`, with `corr(rows, LONG) = 0.86`) by contrasts
measured on the 0.5.35 spelling kernel itself, and tests the control-flow account with hardware
counters instead of a simulated predictor.

- `PREDICTIONS.md`: what is measured, the twelve registered intervals and the frozen decision rule.
  Committed before any run of this recipe.
- `lv_pmu.rs`: the probe (an example compiled in a throwaway copy of the v0.5.35 source with the
  research hooks of `../setup_worktree.py --archive`; nothing under `src/` changes). Modes
  `verify`, `count-warm`, `count-fresh`, `time`.
- `pmu_run.py`: one `perf stat --delay=-1 --control fifo` process per (build, corpus, mode, stream,
  counter group, repeat); at most three programmable events per group, so nothing is multiplexed.
- `score.py`: applies PREDICTIONS.md mechanically (`--selftest` exercises the three verdicts).
- `test_fifo.py`: protocol test against a fake `perf`, so a VM proves the bracket and parsing.
- `run.sh`: `run` (about 45 minutes, one pinned core) and `validate` (VM/CI).
- `../../../.just/long-visit-pmu-i9.just`: `bench-long-visit-pmu-i9` and its validate recipe.

## Scope and coordination

- **Track P only for the counters.** `spell_codes_fast` is shared with Track T (`spell_direct_settle`,
  evacuation, `PageSettlement`), but the evacuation share and the per-tile RLE1+CRC around it are not
  measured here and stay unmeasured in the result. A Track-T in-context capture (the distillate
  recorder pattern) is the follow-up if the price changes the verdict.
- **Fresh pages are accounted, never provisioned.** `count-fresh` maps a new region per block repeat
  and counts `cycles:u`, `cycles:k`, minor faults and the RFO/L2 group with the same encodings as
  `research/composition-probes/direct-prefault-128k-i9/counters_rfo.py` (#3884), so the two join. No
  arm of #3884 or of the output-memory claim (#3871, #3882) is repeated; its journal
  `docs/journal/2026-12-22-fresh-output-matched.md` section 10 still reads "matched i9 cost not
  measured" and this recipe measures only the single-thread first-touch kernel cycles per page.
- The 4-thread shared-mapping effect (VM: 54% of the spelling stage at 4 threads) is not tested here;
  it is the output-memory claim's question.
- An exploratory record: it qualifies no production change.

## Reading the result

`score.txt` ends with `VERDICT CLOSE_AND_MERGE | NAME_CANDIDATE | EXPLANATION_REJECTED | UNMEASURED`.
Per-prediction lines are HIT, MISS or N/A; a miss is reported as a miss. `machine.txt` records the
kernel, THP, governor, turbo and `perf` version, which the first-touch numbers depend on.
