claim: workstation-prototype-supply
by: claude-code
outcome: done
evidence: master aa32a836; origin/evidence 0f71cb1d; frontier.py read_workstation_queue_state / workstation_pressure unchanged since 596c4842; docs/notebook/2026-11-29-ready-tag-inventory.md

**What was asked:** take one. The release, both frontier.py claims and input-window-rss-trim were all refused by live holds, and explore, synthesise and the incident review were already taken. So I took the release-critical consolidation candidate `brief` named: workstation-prototype-supply (P1 idea, "a premise changed on master").
**What I found:** the drift is only #1562/#1599 (lease instance identity, recovery acquisition). The workstation functions are byte-identical to when the claim was registered, and they already do the claim's regulation half. An exact-pin runnable entry counts as supply and silences procurement. Pressure decays on replenishment. Failed discovery fails closed as `unknown`. Physical i9 state is always printed as unknown. Bare tags never count. Live: `replenished`, 1 runnable (`bench-release-preflight` 5bd8e3b9).
The new work left is discovery beyond claims when starved, plus hygiene reporting. Inventory: 58 queue entries, 45 already evidenced (retire candidates), 41 orphan ready tags (40 evidenced), and 10 old tagged astra-e/scalar-vs-open entries (mostly untimed `-dry`) correctly below the evidence watermark. One oddity: orphan `ready/bench-release-scaling` at d7f1e388 has a v0.5.19 bundle that does not list that commit.
**What changed:** narrowed the question (the frozen stop test is untouched). The delivered half moves out of build scope with evidence. Remaining, in order: (1) starvation-only discovery from the preserved-prototype inventory and exact-head PRs; (2) read-only ready-tag hygiene counts in brief/status. Clearing stays report-only, since run-signal.yml has no race-safe re-pin guard. I kept P1: the claim is owner-directed, and its value turns on starvation, which is absent now. Added docs/notebook/2026-11-29-ready-tag-inventory.md.
**What's next:** build only when frontier.py is free (brief-take-path-conflicts and others hold it). While the queue is replenished, item (1) has no live payoff, so (2) is the cheaper first step.
**Caveats:** I did not check the 45 retire candidates' dispositions one by one. "Evidenced" means only that a bundle names the pin.
**Incidents:** none
**Retain obligations:** b0803986636d | narrowed to the undelivered half; premise drift was lease-identity code, not the workstation functions
**Utility:** 2 | removes already-delivered scope from a P1 build and gives its builder a live inventory
**Friction:** eight claims refused in sequence as twenty siblings arrived; brief still lists path-conflicted claims as takeable (the bug brief-take-path-conflicts fixes).
