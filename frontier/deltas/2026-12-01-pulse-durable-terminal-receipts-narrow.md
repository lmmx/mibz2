claim: pulse-durable-terminal-receipts
by: codex
outcome: done
evidence: master 10a0022c; #1987, #1992; swarm/run/20261130T234200Z-81fbdd at 3492b562daa8192a851fe7295b217f7b58566086; frontier/tools/swarm.py:1298-1469; tests/test_swarm.py:1538-1660

**What was asked:** Consolidate the receipt obligation after its recovery premises changed.
**What I found:** A fresh `run recover` reports the motivating run stopped, unregistered and no longer an unfinished recruiter; both charged attempts remain outstanding, with zero archives, zero receipts and unknown native headroom. Administrative closure resolved recruitment exclusion without reconstructing either native completion observation.
**Source check:** `pulse_retire` checks the private binding, checkout preservation, remote evidence and ownership before its sole `_pulse_write`; an earlier audit failure therefore preserves no terminal observation in the run. `_terminal_peers` validates completed evidence/time pairs, and `pulse_recover` reports those receipts, not a separate native-observation lifecycle. The intact-launcher test supplies a fresh `verified=True`; it does not establish a saved observation's validity after native inventory loss.
**Decision:** Retain at P1/idea and narrow to the native-observation preservation boundary. The next take first separates fresh observation, saved observation with established continued validity, and saved assertion with unknown lifecycle. Git persistence and keyed identity establish durable attribution, not proof against later reactivation. The last case remains partial after an unrelated lease repair.
**What changed:** The claim's question names the completed closure and this bounded next step. Its status, frozen stop test, implementation scope and independent scrutiny requirement are unchanged. No historical run, receipt, capacity or admission state was changed.
**What's next:** Pin actual supported lifecycle evidence, then freeze the existing hermetic failure/reconnect cases before implementation. `flux-equivalent-peer-custody` remains dependent on qualified receipts; a saved assertion alone does not qualify refill.
**Caveats:** This is consolidation and source analysis, not an implementation or native capability qualification. The two historic peers remain unresolved.
**Incidents:** none
**Utility:** 2 | Separates a completed registry repair from the still-live evidence gap, avoiding a duplicate repair or unsafe inference from a persisted assertion.
**Retain obligations:** dfae8585ec30 | Closure did not preserve native observations; retain the narrowed evidence contract and all frozen refusal cases.
