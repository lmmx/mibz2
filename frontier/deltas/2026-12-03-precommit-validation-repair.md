claim: precommit-actions
by: codex
outcome: partial
evidence: tests/test_ci_checks.py; https://github.com/lmmx/mibz2/pull/2426

Registration #2444 merged at `50ded8db99e1ce693bd5f4e0be2cf5c1f69f64b8`;
ordinary exact-head acquisition then succeeded. Independent review reproduced
a truncated-status false pass and a newer queued fallback hidden by an older
started success. Both live readers now require complete status/check collections;
run IDs order attempts; unknown states/conclusions cannot become green. The
original frontier failure was a missing delta evidence header (class A), repaired.
Fifteen focused tests, 38 continuation tests and four exact-head tests pass.
The hosted pinned-toolchain fallback passed at the original head; fresh validation
and independent scrutiny of these repairs remain required.
Independent scrutiny also requires a named external context before substitution;
unexplained aggregate failure without that context remains blocking.
