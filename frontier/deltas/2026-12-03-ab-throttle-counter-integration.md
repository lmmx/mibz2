claim: ab-throttle-counter-completeness
by: codex
outcome: done
evidence: https://github.com/lmmx/mibz2/pull/2448; examples/ab.rs

Accepted the preserved parser repair after independent diff review and the full
hosted exact-head checks at 692769124e9123c10a2c367ec16bf37c04e18234 completed green,
including rust, fuzz-smoke, benchmark, packaging, Python, frontier and the legacy
pre-commit status. The two targeted regressions cover incomplete counters and
preserve actual zero plus v1/v2 units. No unsafe code or decoder change is added.

This integration commit changes only the claim disposition and this receipt.
Rust/fuzz/benchmark/packaging/Python inputs remain identical to that green head;
those jobs need not be waited for again under OPERATIONS. Current applicable
frontier, identity and pre-commit checks remain binding. Integration uses the
ordinary reservation and pre/post exact-head gates with expected-head squash.
The earlier partial handoff remains historical; this receipt closes its repair
obligation. No new physical attempt, frozen scorer change or historical verdict
reinterpretation is justified by the prospective observation repair.

Utility: 3 | completes telemetry repair needed for trustworthy future comparisons.
Incidents: none.
