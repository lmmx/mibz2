claim: ab-throttle-counter-completeness
by: codex
outcome: partial
evidence: examples/ab.rs; research/explorations/prospective-throttle-evidence/REPORT.md

Carried #2447's counterexample through ordinary sequential ownership into the ab
collector. parse_throttled_stat requires both counter fields; missing, malformed
or overflowing time now yields unavailable instead of fabricated zero. Complete
v2 microseconds and v1 nanosecond conversion, including true zero, are unchanged.
The availability fact and JSON row already derive from that Option, so existing
mechanisms carry unavailable correctly without a new schema or scorer change.

Validation: all 34 ab tests, cargo fmt and Clippy -D warnings pass on pinned
Rust 1.99.1. Both new Rust regressions cover ten incomplete cases in each unit
mode plus four complete unit/zero cases. The earlier 1.90.0 Clippy run encountered
an unchanged src/parallel.rs let_and_return warning; the pinned run is green.
Frontier and whitespace checks pass. No decoder/default performance change or
new physical run; #2437's frozen VOID is untouched.

Exact-head handoff: PR #2448 on fix/ab-throttle-counter-completeness. Hosted checks
remain pending. Once the exact published head is green, independently take-review
this admitted claim at that head, verify, run the pre/post coord.py gates and merge
with expected head plus explicit squash text. Then finish-review/release. This is
an implemented parser repair awaiting ordinary CI/integration, not a completed
production adoption or permission to waive a failed check.

The first evidence/admission PR merged as d1c2ab0c after exact-head checks; its
exploration lease was released before acquiring this parser scope. One attempted
continuation declaration misreported a failed write as an existing record; no
remote waiter exists. Published and read back incident
2026-12-03T111400Z-78a3ff.md on swarm/incidents; manual exact-head fallback used.

Utility: 3 | removes fabricated validity evidence from future physical comparisons.
Incidents: persisted 2026-12-03T111400Z-78a3ff.md.
