claim: low-thread-open-unification
by: codex
outcome: partial
evidence: [PR #3402](https://github.com/lmmx/mibz2/pull/3402), [route proof and counts](../../research/low-thread-worker-only-adopt/ROUTES.md), [C6 registration](../../research/low-thread-worker-only-adopt/ADOPTION.md), source 305a453956e7640fa56d8209350fabaadcd1ac19, baseline 0164e72d0a7fc7e0924d649e4dd2917b80239f30

The old PR conflicted with the shared full-count worker predicate and its
occupancy check failed. Integrated the preserved pre-data readability fix
(`ea1c945d`) and current master. Extend the full-count predicate to include
2/3 in both constructors. The only executable difference from current master
outside tests is the lower bound on that range. Re-pinned the recipe and
baseline launcher because master changed the default decoder. No new unsafe
code, no change to the December 2 STOP, no workstation dispatch. Corrected
the unmerged December 15 handoff's invalid outcome field to `partial`.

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

Next, independently review the amended registration at the exact PR head,
including its revised pins, then take the ordinary queue and ready-signal
path once the gates pass. Require the registered target-machine verdict
before merging. Update the provisional ledger state and date on adoption.
The exact continuation is `low-thread-open-unification--review-worker-only-0535`.

Utility: 2 | Restores a testable worker choice and separates the two baseline algorithms it replaces.
