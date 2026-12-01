claim: flux-equivalent-peer-custody
by: codex
outcome: done
evidence: master 10a0022c9179be1fb8b0400874b05d2e4ce780ea; #1987 / cee4e8fc980c5f102cc584d1aefddbdff49a9b3b; #1992 / 58a83dd64018ed762a4a40aac0e25a55d16a2457; run 3492b562daa8192a851fe7295b217f7b58566086

**What was asked:** Consolidate the proposal after its recovery premise changed; retain the release-critical obligation and frozen tests.
**What I found:** Fresh `run recover 20261130T234200Z-81fbdd` reads `stopped`, `registered=false`, `unfinished_member=false`, two outstanding attempts, zero archives/receipts and unknown native headroom. The old recruiting reservation is resolved; its closure supplies no native completion or capacity evidence.
**Remaining distinction:** On the pinned source, `run_start` restricts terminal custody to pulse. `pulse_retire` publishes only after preservation, evidence and ownership audits, so a failed audit still loses the unpersisted native observation across reconnect. `_terminal_barrier` separately requires recovered capacity. The existing recovery tests preserve these distinctions, including dirty work and unresolved ownership after closure.
**What changed:** Narrowed the claim's question to the remaining qualification: reconnect-safe completion and exclusion of reactivation, independently measured reusable capacity, and bounded waiting/cancellation by the same custodian. The existing expired-run handling is a baseline to reuse, not a second implementation. Status stays `idea`; no gate, stop test, run record or launch authority changed.
**What's next:** Use `pulse-durable-terminal-receipts` for the completion-evidence dependency. A supported-capability assessment may validly conclude that equivalent asynchronous flux remains unavailable. Neither finite-swarm completion nor a pulse receipt alone qualifies refill; a build successor still needs the claim's original evidence and authority.
**Verification:** Re-read the implementation and hermetic recovery/terminal test cases; read-only live diagnosis above. `frontier.py check` and whitespace checks pass. This prose-only consolidation does not execute a new lifecycle experiment or establish a runtime capability.
**Caveats:** This is a scoped obligation decision, not a capability certificate. No claim that every hosted runtime lacks archival, cancellation or reusable slots; no inference about the historic peers beyond the preserved ledger.
**Sensed:** Two earlier acquisitions lost ordinary contention; neither granted ownership and no work was duplicated.
**Incidents:** none
**Utility:** 1 | Removes a completed prerequisite from a live question and prevents confusing administrative closure with refill qualification; no decoder change.
**Retain obligations:** f8b8a6b5240b | The closed recruiting record does not supply reconnect-safe completion, recovered capacity or bounded asynchronous custody; keep the distinct qualification at idea with the existing gates.
