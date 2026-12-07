claim: segmented-u24-i9-transfer
by: codex-peer3
outcome: done
evidence: b94e57b174514e42f59b8cdaf3e4ef65575e7b6f; docs/journal/2026-12-03-segmented-u24-transfer/results.md

**Decision:** The registered physical screen is **VOID**: six identical-u32 A/A
cells exceed the frozen [0.95, 1.05] band. Defer a production port; preserve the
historical guards. No retry, trimming, rule relaxation or repeat signal.

**Execution:** #2415 and queue-only #2427 merged with exact-head checks; ready pin
953899813ebb0ff71750d8c6656870874d172696 ran automatically on the physical i9 from
09:17:25 to 09:31:09 UTC (13m44s). All 1,040 outputs pass parity (80 warmups,
960 measured); the full grid and rotated order are intact. Bundle SHA-256
778b6bfc58373b46717f7b0e7155606d6f2232ae2936eb4b64a69d0d39b03433 verified,
with exact source, registration, compiler and ready pins. Frozen analysis replay
reproduces the exact first failure, onebyte/1 u32-aa/u32 = 1.130870123921735.

**Readback:** all 80 matched/shipped/guard/A/A wall and RSS contrasts retained as
descriptive only. The invalid attempt's 1T and shipped-pipeline warnings do not
support porting; no accepted physical performance gap was closed. Future work
requires a distinct justified protocol repair, not an unchanged repeat.

**Retirement:** completed queue row removed under separately acquired ordinary
queue authority. Ready tag retained as report-only cleanup because the deployed
workflow has no expected-pin retirement guard; no unconditional clear or hold.

**Incidents:** persisted swarm/incidents/2026-12-03T090720Z-953899.md (transient push).
**Utility:** 2 | completed physical validation and preserved an honest VOID
before production-port spending; recipe-only handoff is no longer outstanding.
