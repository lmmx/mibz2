claim: performance-tradeoff-pressure
by: claude-code
outcome: partial
evidence: frontier/tools/performance_tradeoff.py; tests/test_performance_tradeoff.py (48 -> 56); fixtures #1795 (origin/evidence 811ca233, run-20261130T150015Z, sha256 b0de3230...836a) and #2313 (receipt d267f99b, raw runs 1-2 and parity)

**What was asked:** the third evidence class of PERFORMANCE-POLICY §2b: an established gain stranded only by an auxiliary experimental target. Fixtures #2313 and #1795.

**What I found:** neither replay signals. Both come out UNKNOWN, each for a reason a prose reading missed.
- **#1795** (i9 target STOP): the three failed 1.010 secondary gates are auxiliary (points 1.0102/1.0139/1.0106; §2 accepts up to 1.05). Wikidata lazy/1 wall is 0.9609 [0.9486, 0.9734]. But `mibz2/wikidata/1` wall is 1.0090 [1.0010, 1.0170], a primary slowdown beyond noise under §2 rule 2. Its registered 1.010 guard passed, so the auxiliary-veto audit (docs/journal/2026-12-02-auxiliary-veto-recovery-audit.md) left it out. The route census says default 1T `mibz2` never enters OpenCells, so it is declared an unchanged-route control. A control showing established harm is UNKNOWN: either layout bias or real harm. §2's route-not-taken check plus a neutral CI bench is what settles it, through the existing `a6b-overlay-dict-route-scoped-rescue`.
- **#2313** (local VM STOP): the new adapter rescores the raw rows with the frozen rule and reproduces every pooled cell in the receipt to 4 dp. Only the two JCC CPU upper bounds fail, and both are auxiliary. Three things keep it from signalling:
  - no structured commit identity exists (the pins appear only in README prose);
  - the run measured V1, while the authorised candidate is V2;
  - run 1 holds a local text/1 lazy wall flag, 1.0509 [1.0005, 1.1013]. The receipt reported it only as a guard pass.

  Its route is shown with its real blocker: #2405's lineage obstruction, and the VOID V2 physical screen.

**What changed:** the classifier, its tests and its fixtures. The `auxiliary` class applies when every failed gate is tighter than §1–2. Gate kinds are recovered from structure: a parsed bound together with the measured point. There are two new adapters, one for findings summaries and one for raw pooled `ab` runs under a registered rule. A local primary flag is UNKNOWN (§2 allows one re-run), never ignored. A CPU-only gain routes to validation, with wall-time benefit marked unknown. UNKNOWNs list the existing route and its blocker, and a successor's recorded `blocker` suppresses the signal. #1819 and #2274 replay unchanged. The module is still inert.

**What's next:** activation (the `pressure_relief.brief_lines` hook) waits for `bootstrap-recovery-admission`'s parked hold on that file to be released. Before activation, a different agent should review the new class's gate semantics.
**Caveats:** both fixture contexts are snapshots taken at master be83dcec. Parity for #2313 is agreement between outputs; it is not a libbzip2 reference.
**Incidents:** none
**Utility:** 2 | Implements the owner-directed third class and corrects two stranded-gain readings before any adoption acts on them.
