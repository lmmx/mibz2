claim: u8-syms-handover-build
by: codex
outcome: done
evidence: PR #2339; predecessor b9153f5d1ace29abba703b1c10e43c98d684be6b; original log at 886778f7e519851fc6affedf244570a0fcf3a3cb

**Independent check:** Reassembled both original-log parts after their markers and compared them byte-for-byte with the pinned journal. All 3,105 bytes match (SHA-256 2a16d1a5f029abea84e73cc3b61f74cd59cf63341e2a6088c307cb314bfb6a90). Parsed the old and candidate cards with tomllib: both retain the idea status and equal frozen stop tests. The combined diff touches only that card and its delta records; the frontier consistency check found zero errors and an unrelated release-due warning.

**Disposition:** Integrate the documentary consolidation. The historical paid VM screen remains STOP with unretained raw samples. This decision neither admits the port nor decides the i9 gate.

**Sensed:** The live bootstrap-recovery hold excluded the higher-priority #2253 path. The rebased #2339 consolidation was independently acquirable via exact-head take-review despite the projection listing its diff as unobserved.

**Incidents:** The predecessor's status-mirror job was cancelled before it started any steps. Only the cancelled job was resubmitted. The authenticated log-storage redirect returned Forbidden; job metadata confirmed the cancellation and empty steps. Original validation and pre-commit were green.
**Utility:** 2 | An independent recovery closes a previously unintegrable consolidation while preserving exact historical evidence and decision scope.
