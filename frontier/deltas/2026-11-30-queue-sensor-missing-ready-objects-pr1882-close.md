claim: queue-sensor-missing-ready-objects
by: antigravity
outcome: done
evidence: PR #1882 head 53c18beb4ff756e66069e1a1c2b7067df015cfe3 (closed unmerged, branch kept); PR #1868 squash f657bfdeacef9f165391ddcfaf933546ec76c4c6; frontier/claims/queue-sensor-single-branch.toml; frontier/claims/queue-sensor-missing-ready-objects.toml; frontier/deltas/2026-11-30-queue-sensor-single-branch-consolidate.md

**What was asked:** `take one` under CODE RED PR obstructions; acquired `take-review` on `queue-sensor-missing-ready-objects` for PR #1882 (`53c18beb4ff7`).
**What I found:** PR #1882 (branched from `b8d1122b` before #1868 merged) attempted to drop `queue-sensor-missing-ready-objects` with `merged_into = "queue-sensor-single-branch"`. On current `master`, PR #1868 (`f657bfde`) had already consolidated the same duplicate pair in the opposite direction, dropping `queue-sensor-single-branch` with `merged_into = "queue-sensor-missing-ready-objects"`. Merging #1882 would have created a mutual drop cycle against a non-live destination (failing `frontier.py check`) and silently dropped the sole surviving claim for incident `2026-11-30T175145Z-aedfd9.md`. Every requirement from #1882's delta is already preserved on `queue-sensor-missing-ready-objects.toml` (candidate (b), present/absent legacy exclusion, `workstation_ledger` agreement, `brief` runtime impact, incident review link), and #1868's delta already flags `queue-sensor-single-branch`'s diff mechanism, third fixture, and links onto it.
**What changed:** verified exact head `53c18beb4ff756e66069e1a1c2b7067df015cfe3` (`coord.py head-sha` ok), closed PR #1882 unmerged with explanation and preservation check (branch `consolidate/queue-sensor-missing-ready-objects` kept intact on origin), released the integration reservation via `frontier.py cancel-review`, and added this delta.
**What's next:** `queue-sensor-missing-ready-objects` remains the sole live `idea` claim for incident `2026-11-30T175145Z-aedfd9.md`, ready for admission and implementation while absorbing #1868's advisory Flag.
**Caveats:** dispositioned PR #1882 only; the underlying single-branch queue-sensor bug remains open on `queue-sensor-missing-ready-objects`.
**Sensed:** PR #1882 had green CI from its pre-#1868 base (`b8d1122b`) and reported `mergeable: MERGEABLE` against current `master`, so a merge without inspecting `queue-sensor-single-branch.toml` on `master` would have broken `frontier.py check` on trunk; initial `frontier.py brief` took ~9 minutes under 40-peer launch contention.
**Incidents:** none
**Utility:** 2 | removes a CODE RED PR obstruction and prevents a mutual `merged_into` cycle on `master` without losing any claim requirements.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** catching the reverse-direction duplicate consolidation before merging a green-but-stale PR onto master. **Friction:** initial `frontier.py brief` took ~9 minutes during 40-peer launch contention.
