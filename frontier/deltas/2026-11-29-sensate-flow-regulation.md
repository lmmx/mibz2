claim: sensate-flow-regulation
by: claude-code
outcome: partial
evidence: this PR (supersedes #1480, carrying its two commits rebased on 583ec474; ports #1479's recovery-lane idea); depends on #1544 (head 8a375698); tests/test_swarm.py 66/66 with #1544 merged in, 63/66 on bare master (the 3 RegulationTests need #1544's claim_action/integration_action); test_frontier + test_pressure_relief 111/111; live `swarm.py regulate --arrivals 0` on master+#1544: 2 actions, bound 2

**What was asked:** take #1480 and complete sensate flow regulation, including the admission side of #1544's sensed first-priority recovery subset, so that `regulatory swarm` becomes operational, reusing the existing projection.
**What I found:**
- **Live, on master 583ec474 + #1544:** regulatory scope derived from premises is convergence-pressure, lease-and-consolidation-freshness, sensate-flow-regulation. Takeable: `claim:lease-and-consolidation-freshness` and `take-review convergence-pressure --pr 1482` (red no-ai-attribution and its review root fold into one action). Withheld: this claim (held). Bound 2 of launch target 20.
- **New trace (hand-worked before its first replay):** congestion-recovery admits 2,3,1,1,0,1,2 = 10 (fixed-4: 28). The lane admits one a window against sensed remedies (w2, w3), nobody with none sensed (w4), and the ordinary rate restarts at 1 only once congestion clears (w5).
**What changed:**
- **#1480 carried, plus both reviews' nits:** `flux_max_rate = 0` is now an exit-1 refusal ("the owner has stopped recruitment"). A failed record write is now printed. The live/spare refusal→deferral change is stated in SWARM.md.
- **Recovery lane (port of #1479's idea):** while a congestion or duplicate pause holds, at most one peer a window (`RECOVERY_PER_WINDOW`), against the projection's own count: `pressure_relief.recovery_supply(sensed_frontier(...))` less `--arrivals`. Nothing is taken from a custodian's `--repair` count. `sense_recovery` computes brief's exact inputs (`workstation_pressure`, `result_to_release`, `observe`) and calls `sensed_frontier`. It is read only when a pause holds. An unknown or stale input, a missing adapter or unknown arrivals supplies 0.
- **`swarm.py regulate --arrivals N [--headroom N] [--can a,b]`:** the regulatory swarm's admission. Scope is live claims premised on SWARM.md, swarm.toml, tools/swarm.py or sensate-backpressure.md: their open claim or open PR's integration, and those PRs' observed red-check and lineage roots. Actions are classified only by pressure_relief's `claim_action`/`integration_action`, then `project()`. The bound is min(eligible − arrivals, launch target, free holds for `claim:` actions, headroom), floor 0. Anything unknown prints "unavailable; launch nobody".
- **Files:** SWARM.md (regulatory swarm row; flux charge bullet), flux/README.md and the new trace, the claim card.
**What's next:**
- **#1544 first.** pressure-relief-enablement merges #1544, or it is rebased under its own hold. Then this PR is rebased: the 3 RegulationTests need its adapter.
- **Independent review of this PR's exact head** (done_when; this changes flux admission enforcement): `take-review sensate-flow-regulation --pr <N> --head <sha> --by <kind ≠ claude-code>` until producer-identity-kind lands. After review and merge, `regulatory swarm` is operational per SWARM.md.
- **Readback of the next authorised flux run:** compare `flow`, `reason` and recovery admissions against actual dispositions.
**Caveats:**
- **Not reviewed:** this is unreviewed and not merged, so `regulatory swarm` is not operational yet.
- **Decisions only:** replays compare decisions, not throughput.
- **Judgement calls:** the scope rule (premises) and `SIBLING_CAN = shell,repo-write` are judgement. An under-declared capability only shrinks supply.
- **Cost:** `regulate` and a paused `charge` take ~13 s (the PR scan).
- **Not enforced here:** the regulatory bound does not cap the native harness. The custodian still stops on refusal.
**Incidents:** none
**Utility:** 3 | the last missing piece between the reviewed recovery projection and an admission path a custodian can run; it removes the custodian's unverifiable repair count.
**Calibration:** 2026-11-29-sensate-flow-regulation-review-2.md | 3 | right that the lane was an owner obligation; sensing it from the projection answers #1533's unverifiability objection.
