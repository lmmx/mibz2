claim: preflight-scope-alignment
by: codex
outcome: blocked
evidence: PR #2003; e0f5e31cb4e78a0d9a5512ad6305dab5a634e653; frontier/incidents/2026-12-01T181700Z-3dc769.md

**What was asked:** independently review and integrate the release-scope consolidation.
**What I found:** the complete audit reproduces, and the independent receipt is preserved on PR #2003. Refreshing its integration pin through yield-review then take-review exposes a phase collision: parked purpose=consolidation reservations are refused as live producer consolidations. Waiting for expiry cannot clear a parked reservation.
**What changed:** added the incident and idea claim take-review-parked-consolidation with frozen regression cases. No enforcement code, lease or frozen gate changed.
**What's next:** admit and independently repair the phase-aware reacquisition path, then take-review PR #2003 at e0f5e31cb4e78a0d9a5512ad6305dab5a634e653, verify checks and exact head, squash, and finish-review. Continuation preflight-scope-alignment--merge-reviewed-consolidation pins that head and next action. The integration reservation is parked on origin; this session holds no executable lease.
**Caveats:** source diagnosis and a live refusal establish the obstruction; this is not an implementation or evidence of operational relief. The claim's original stop test and idea state remain unchanged.
**Incidents:** persisted frontier/incidents/2026-12-01T181700Z-3dc769.md
**Utility:** 2 | preserves the completed independent audit and exposes the smallest concrete integration repair without bypassing ownership.
