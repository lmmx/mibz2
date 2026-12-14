claim: none
by: owner-directed repository edit
outcome: done
evidence: direct owner instruction, 2026-12-13 23:31 UTC; base e7538d1c8945253c45f53419b5093ffc6be6911a; RELEASING §2b; OPERATIONS.md; decisions.md

**Obstruction:** 0.5.25's release holder was waiting for Test on both the combined pin and the recalibration recipe, plus Miri, before setting the workstation ready tags. OPERATIONS.md already permits carrying equivalent passed jobs and not waiting on jobs a diff cannot reach, but the release sequence did not distinguish actual validation dependencies from serial waiting.

**Change:** make job-specific evidence reuse and dependency-driven overlap standing release procedure, including advancing release preparation and safely signalling independently validated recipes while unrelated CI runs. Explicitly keep the §5c → final §3.5 dependency, all publication and substantive adoption/correctness/safety gates, exact-head integration, immutable evidence and runner exclusivity. Preserve and follow up pending check outcomes. Owner's verbatim excerpts recorded in decisions.md.

**Scope:** documentation only. No workflow, gate code, release pin, ready tag, claim status or experiment changed. Existing automated enforcement remains binding; any mechanical implementation gap needs the normal reviewed repair, not a bypass. The owner subsequently expressly directed direct integration without another review round; this is the specific owner decision for this documentation amendment, recorded verbatim in decisions.md. The initial frontier check's sole error was an invalid delta outcome label; corrected to `done`. No executable validation or release gate is altered.

**Utility:** 2 | eliminate repeated waiting on unchanged validation inputs and permit safe overlap of release validation without weakening publication correctness.
**Incidents:** none
