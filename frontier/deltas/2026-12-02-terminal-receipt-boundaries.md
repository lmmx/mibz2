claim: pulse-durable-terminal-receipts
by: codex
outcome: done
evidence: e52cb3e7; docs/notebook/2026-12-02-terminal-receipt-boundaries.md

**Decision:** Retain P1/idea, with a narrower supported implementation boundary. The hosted runtime supplies current status and reactivation but no durable completion event or reactivation history; persisting an assertion does not establish its continued validity after reconnect.
**New source finding:** Stopped runs have two guards: `pulse_retire` refuses them, and `_recovery_lineage` rejects descendants of a stopped record while checking closure counts against that ledger. Removing the first guard alone cannot support late evidence safely. Preserve historical closure and recruitment finality in any separately reviewed evidence contract.
**What changed:** The question records the runtime limit and the second guard. Partial observations may survive an audit failure; finalisation still needs fresh independent native completion or separately established continued validity, plus all existing audits. No new receipt route, implementation, launch, historical-run mutation or native retirement.
**Validation:** Two existing hermetic terminal-preservation/ownership regressions pass (5.598 seconds). Parsed TOML confirms every field except question, including frozen stop_test and done_when, is unchanged. No native completion was inferred from the available status inventory.
**Integration:** Producer `verify` correctly refuses an idea consolidation as implementation. After release, use independent `take-review` on this card-plus-records PR, then verify and exact-head gates. Implementation still needs admission and an ordinary hold.
**Incidents:** none. A lost admission CAS returned no ownership; fresh acquisition succeeded before this work.
**Utility:** 2 | Pins a concrete unsupported reconnect case and a second stopped-state guard, preventing a nominal persistence fix from producing an unreadable recovery lineage.
**Retain obligations:** aaba412bd941 | The partial-observation gap remains; narrow to supported native evidence and preserve stopped-run lineage, with frozen refusal cases intact.
