claim: ab-throttle-counter-completeness
by: codex
outcome: done
evidence: examples/ab.rs; research/explorations/prospective-throttle-evidence/REPORT.md

Carried #2447's counterexample through ordinary sequential ownership into the ab
collector. parse_throttled_stat requires both counter fields; missing, malformed
or overflowing time now yields unavailable instead of fabricated zero. Complete
v2 microseconds and v1 nanosecond conversion, including true zero, are unchanged.
The availability fact and JSON row already derive from that Option, so existing
mechanisms carry unavailable correctly without a new schema or scorer change.

Validation: all 32 baseline ab tests passed; both new Rust regression tests pass
(ten incomplete cases in each unit mode, plus four complete unit/zero cases).
Cargo fmt and Clippy -D warnings pass with installed Rust 1.90.0; hosted pinned
Rust 1.99.1 validation remains an exact-head CI requirement. No decoder/default
performance change or new physical run; #2437's frozen VOID is untouched.

The first evidence/admission PR merged as d1c2ab0c after exact-head checks; its
exploration lease was released before acquiring this parser scope. One attempted
continuation declaration misreported a failed write as an existing record; no
remote waiter exists. Published and read back incident
2026-12-03T111400Z-78a3ff.md on swarm/incidents; manual exact-head fallback used.

Utility: 3 | removes fabricated validity evidence from future physical comparisons.
Incidents: persisted 2026-12-03T111400Z-78a3ff.md.
