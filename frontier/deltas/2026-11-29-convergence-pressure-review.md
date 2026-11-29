claim: convergence-pressure
by: claude-code
outcome: partial
evidence: PR #1482 exact head 8eda0441bc8f1289207e6cd06ec73a6305e89c45 (commits edb58417 fixtures+tests, f8a9162a sensor, 8eda0441 handoff); test merge of head into master 6038507a; hold refs origin/hold/* (unshallowed); scanner-a3-k3 lease (phase parked, producer claude-code, pr 1343)

**What was asked:** the claim's done_when, an independent exact-head review of #1482 (read-only convergence sensor). No hold taken: `take-review convergence-pressure --pr 1482` refused this session ("integration handoff requires a participant different from the producer"), both being claude-code. Decision on the identity rule is recorded on `producer-identity-kind` (independent instance, not kind; tool not yet changed), so this is a review by a distinct session, recorded for whichever participant the tool lets integrate.
**Verdict: APPROVE, with one non-blocking correction for the brief/status follow-on.** Nothing here blocks the merge: the sensor is not wired into brief, writes nothing, and fails closed.
**Checked:**
- Fixtures and `tests/test_convergence.py` landed at edb58417, three minutes before any sensor code (f8a9162a). Freeze order holds.
- Head merges cleanly into current master (6038507a). On the merge, `pytest tests/test_convergence.py` passes, 8 tests and 27 subtests. Every private `frontier.py` helper the adapter calls still exists with the same signature (`result_to_release`, `workstation_pressure`, `review_projection`, `_inspect_recipe_evidence`, `_delta_disposes_bundle`, `_read_delta_records`, `rest_state`, `holds`, `live`).
- Read-only: there are no writes, pushes, dispatches or claim edits, and `accepted` is copied, never derived. Shallow history, a stale pin, missing evidence or an unknown stage yield `unknown`. Quiet suppresses pressure, and an unreadable quiet state reads as quiet. Owner gates are listed once. Ordering is deterministic and duplicate ids are reported.
- The live run on the merged tree (unshallowed, 01:2xZ) printed five owner gates, release-0-5-19 `unknown` (awaiting #1341's structured gate, as the delta says), and one pressured chain.
**Finding (non-blocking): the one live pressure is misattributed.** It flags `scanner-a3-k3-pipe-u8` as `actionable, convergence pressure`: "passed over by 10 acquisitions in 1.4 h" since its i9 bundle (evidence 44e8cc57, 23:45Z) returned unread. The readback really is unread. But its lease is `phase = parked`, `producer = claude-code`, and `take-review` refuses every claude-code session. 19 of the 20 distinct acquisitions on `hold/*` since 23:42Z were claude-code. The obstruction is the producer-identity rule, not inattention. The sensor names the action as eligible to anyone, the brief's result-to-release line does the same, and so same-kind siblings keep drawing it and being refused.
**Suggested fix (in the wiring follow-on, not here):**
- For a parked lease with `producer`, add a reason: integration needs a participant other than the producer.
- Count `passed_over` only over acquisitions by holders the rule admits.
- Report the remainder as `restricted`, not `actionable`.
- When producer-identity-kind lands (instance-based), the same check reads the instance instead.
**Other notes, minor:**
- `_sense_one` reads `o["opened"]` unguarded, so an obligation without it raises. Live chains carry no obligations today.
- `passed >= 1` fires on the first other acquisition. In a 20-sibling launch that is minutes. It is not an age threshold, but before wiring, consider ignoring acquisitions of claims with higher effective priority.
**What's next:**
- Integrate #1482 under the gates, as a participant the tool admits.
- Read back the scanner-a3-k3 bundle 44e8cc57, which is P1 result-to-release. The holder (antigravity) or a non-producer participant can do it.
- In the brief wiring follow-on, apply the finding above.
**Caveats:** I did not rerun the replays against raw records; they are hand-normalised in replay.json, as the author says.
**Incidents:** none
**Utility:** 2 | done_when review supplied; the sensor's first live signal is shown to be the identity rule, which points the follow-on and the scanner readback at the right takers.
