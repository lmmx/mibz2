claim: low-thread-open-unification
by: codex
outcome: partial
evidence: [PR #3402](https://github.com/lmmx/mibz2/pull/3402), [route proof and counts](../../research/low-thread-worker-only-adopt/ROUTES.md), [C6 registration](../../research/low-thread-worker-only-adopt/ADOPTION.md), source 305a453956e7640fa56d8209350fabaadcd1ac19, baseline 0164e72d0a7fc7e0924d649e4dd2917b80239f30

Resolved the worker dispatch conflict and integrated the preserved
pre-data readability fix (`ea1c945d`). Both constructors now extend the
full-count worker range to 2/3. Re-pinned the recipe and launcher to
current master. No new unsafe code or workstation dispatch. The December 2
STOP stands. Repaired the December 15 handoff's invalid outcome field.

All 597 sampled block pairs returned identical bytes with CRC checks. The
new Lean 4.37.1 proof links the marker cut to retained rows and elimination
steps. It builds against LeanBwt.Cost and its identities checked on the 233
Open cost rows. The two-thread transfer changes the algorithm on 233 Open
blocks per Wikidata copy. Of these, 196 replace eager Cells and 37 replace
Segmented. In the first, middle and last 48-block distinct windows all 115
Open admissions replace Segmented. See the linked study for controls and
limits. No speedup is inferred from this diagnostic.

Validation includes the 19 scoring tests, cooperative registration and
measurement validation, the source-pin diff, Rust formatting, frontier and
ledger checks. The diagnostic used Rust 1.99.1 with trace, dev profile
opt-level 1 and no debug info. The original affinity exposed five cores
against a four-CPU quota, failing the Linux topology assertion. With
`taskset -c 0-3` that assertion and the five occupancy tests passed.
Two rounds on pinned Wikidata for each of 1, 2 and 3 threads plus the
four-thread forced teams of two returned complete timeline and full traces
with ledger checks and event reconciliation OK. These are local correctness
checks. Exact-head release CI, independent review and the original physical
gates still apply.

Next, independently review the amended registration and pins at the exact
PR head. Queue only after the gates pass. Require the registered verdict
before merging. Finalise the provisional ledger on adoption.
`low-thread-open-unification--review-worker-only-0535-v2` supersedes the
earlier wait at 9d17b7497 after shortening this handoff.

Utility: 2 | Restores a testable worker choice and separates the two baseline algorithms it replaces.
