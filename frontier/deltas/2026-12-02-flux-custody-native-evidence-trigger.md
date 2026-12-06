claim: flux-equivalent-peer-custody
by: codex
outcome: done
evidence: cb6fc017f0441e3878387bc6c75c908c36661396; #2212 / 7234284b5ec30af41f4a036b8b75bdbd9f0cabdf; frontier/claims/pulse-durable-terminal-receipts.toml; frontier/deltas/2026-12-02-terminal-receipts-integration.md

**Decision:** Narrow and retain P1/idea. The earlier consolidation's upstream dependency now has a supported/unsupported native-observation contract, but its implementation remains an idea. Use that contract directly; another unchanged source-only custody review does not advance equivalent flux.

**Evidence boundary:** The available collaboration interface has current status inventory and explicit reactivation, with no exposed durable terminal event, lifecycle generation, reactivation history or atomic retire-and-attest operation. This corroborates the boundary recorded by #2212; it does not establish the lifecycle or capacity of any peer. `run_start` still restricts terminal custody to pulse and omits dedicated-custodian binding for flux. The existing preservation/capacity and unattributed-ownership regressions still pass.

**What changed:** Only the claim's question. The next useful qualification starts from changed relevant native evidence or an inspectable continuous-custody guarantee, then names separately the proof of continued terminality, fresh reusable capacity, and bounded same-custodian waiting/cancellation. Reuse the existing partial-observation dependency rather than duplicate it. The remaining flux proposal still owes dedicated binding and its asynchronous admission/deadline/reconnect traces. Missing capabilities remain a scoped unsupported outcome; no new live launch, build successor, gate or budget is authorised. Status, priority, frozen stop test, completion criteria and owned paths are unchanged.

**Validation:** Parsed TOML comparison shows `question` is the only changed field. Two existing hermetic terminal-preservation/capacity and legacy-ownership tests pass (2/2, 6.912 s). `frontier.py check` reports 0 errors and one existing open-claim-cap warning (15 open; no claim admitted here). `git diff --check` passes. Retain fingerprint below is computed from the resulting question and current successors, not the old card.

**Next:** Publish this consolidation-shaped PR and release the consolidation hold. An independent participant can acquire its exact head with `take-review`, verify, apply ordinary merge gates and finish the reservation. The producer's consolidation-only `verify` refuses implementation while the claim remains idea, so this session does not merge around that boundary. After integration, take the qualification again only on the changed evidence named above; retain the unresolved P1 obligation.

**Sensed:** The first recovery acquisition (#2253) was refused by an overlapping live reservation; the input-window admission decision was already held. No duplicated implementation followed. Independent single-branch full-history clone, live GitHub access and atomic consolidation acquisition succeeded.
**Incidents:** none.
**Utility:** 1 | Removes repeated source-only qualification as a next action and carries the precise unresolved native-evidence boundary forward; no decoder or runtime-capacity result.
**Retain obligations:** 83389bc8959f | The P1 equivalent-flux obligation remains; narrow the next useful take to changed native evidence or an inspectable continued-custody guarantee, reusing the existing receipt dependency and preserving all frozen gates.
