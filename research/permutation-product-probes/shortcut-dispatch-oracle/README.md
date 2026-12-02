# Bounded orbit shortcut dispatch oracle

## Frozen question and budget — 2 December 2026

Source: master `ed9ce09139c2015fc86a993a9ee80ada61a710e8`, especially
`frontier/atlas/products/2026-12-02-selective-partial-contraction.md`, whose
hybrid contract permits overlapping shortcuts. That receipt establishes
exactness and measured particular consumers, not optimal dispatch.

Question: does taking the longest available certified shortcut minimise
visits for a fixed finite labelled orbit segment? If not, give an exact
reference oracle and determine whether optimal visit savings is a submodular
set function of available shortcut records (the premise needed for familiar
diminishing-return selection guarantees).

Contract: a finite permutation p on n original rows, departure labels,
marked start s, requested length H >= 0, unit fallback at every row, and
zero or more certified shortcuts (row, length d >= 2, destination p^d(row),
ordered d departure labels). One dispatch costs one visit regardless of
length. A final shortcut may emit only its requested prefix; final state
must be p^H(s), not the full shortcut's endpoint. Every shortcut must be
validated against p and labels. Arbitrary cycles and H greater than a cycle
length are permitted. No claim about malformed compressed input or decoder
adoption is made by this finite-permutation reference.

Decision rule, before implementation/results: retain an exact dynamic
program only if it agrees with independent exhaustive path enumeration and
both its emitted labels and final original row match literal traversal.
Supply explicit counterexamples if greedy or submodularity fails; preserve
all findings even if no counterexample is found. Inspect whether the oracle
requires an orbit transcript and charge that work explicitly. This is a
reference/falsifier, never a compact representation or paid speed claim.

Finite budget: one session up to 60 minutes; enumerate all n <= 4
permutations, all per-row choices of absent or one shortcut of length 2..n,
all starts and H=0..2n; row-distinct labels expose ordering errors. Add 1,000
seeded multishortcut cases (seed 20261202, n <= 12, H <= 3n), binary labels,
invalid-contract cases, and constructive families up to H=256. No timing,
real-corpus scan, external dependency, production edits or workstation run.
An independent exhaustive search may be memoized only by remaining offset.

Cost ledger to report: validation over all shortcut labels; literal orbit
materialisation H+1 rows; option inspection at visited offsets; DP and path
storage; consumer output H labels; all shortcut word storage. A theoretical
visit advantage does not imply any elapsed-time advantage.

## Additional proof falsifier — before its run

The initial run established the greedy gap and selection counterexamples
in `results.json` (224,669 exhaustive cases; 4,674 strict greedy losses).
A distinct rescue condition is full suffix closure: every interior row of
an available shortcut can finish its remaining suffix in one visit. Test
this condition on the same 1,000 seeded inputs, adding their certified
suffix records and requiring greedy to equal optimal. This remains inside
the original session/case budget. The existing result is preserved as
`initial-results.json`; closure results extend rather than replace it.
