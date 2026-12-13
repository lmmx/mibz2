# Initial streaming sweeps: frozen exploration contract

Claim: permutation-constructor-golf--rauzy-initial-sweep.
Frozen before measurement, 8 December 2026.

Reference: #2927 at 0ca2ebf958c25d2d22cdefc32ad289240b5e8157,
whose exact library source is retained in `src/reference.rs`. Closest prior is
#2897 at 5309c482e67d3319c2fa0356243e630b08e39dd5: right-to-left
free-closure sweeps without an executable labelled consumer or paid timing.
#2914's wake rule explains why the remaining scheduler must still wake participant
ends and landing waiters. This experiment changes only initial execution order:
dense descending-coordinate free sweeps replace initial ready notifications and
heap work for the moves they execute. Grammar/marker mutation, remaining g2
scheduler, dense endpoints, dense waiters, and actual emission stay unchanged.
The independent endpoint-bootstrap and readiness-dedup investigations are excluded.

Inputs are all nonempty byte columns and valid primary rows; outputs are exactly
the shipped Plain inverse-BWT bytes, including periodic/multicycle columns. Empty
columns, invalid primary, and zero lanes are rejected as in the reference. The
candidate performs one or two descending scans over row coordinates, executes
each free corner when encountered, and then bootstraps the ordinary g2 scheduler
with its existing full scan. No free-closure equivalence or exact issue-trace claim
is required: exact bytes and termination are. No unsafe or production changes.

Pre-data comparison: five alternating rounds of reference g2-8, sweep1 g2-8,
sweep2 g2-8, and shipped OpenCells on all available checked-in text/runs/pattern
and pooled-division random/records blocks. No fitted selector. Development panel
is text/runs; pattern/random/records are guards. Preserve each arm independently.
Report construction, emission, C+E including product destruction, grammar and
terminal allocated capacity, sweep steps/scans, and separate-process peak RSS.
Input scanning/MTF and oracle building are outside each equally defined C+E and
are separately reported. Every timed output is compared byte for byte.

A candidate establishes a local improvement only if its median paired family
C+E ratio is <=0.95 on text and runs, every corresponding per-round ratio is
<1, and guard medians are <=1.05. Report all results even on failure. VM noise
or failure means no established gain, never an i9 or decoder performance claim.
Run both references/candidates in one binary and alternate order. No rerun of an
unchanged failing arm to obtain a pass. A distinct source-grounded refinement
may be appended with its rule before data, retaining earlier verdicts.

Exactness first: exhaustive binary columns through 10 and ternary through 7,
every primary and lanes 1/8, both sweep counts; deterministic larger edge cases;
invalid arguments. Finite budget: 75 minutes implementation/repair and at most
15 CPU minutes test/timing, one five-round corpus screen per distinct variant.
Stop on correctness obstruction, exhausted budget or a complete reusable receipt.
Wikidata is not present and remains unmeasured. No workstation queue or spending.

## Appendix A: immutable readiness composition, frozen before its data

The initial five-round screen is complete. Both sweep arms fail runs; two sweeps
also fail pattern. These verdicts and data are retained. An independently
implemented readiness component at
`9eb2b551ef09d4c98d73ec473d40d7a67f3dbea6` is now available: per-step
notification deduplication plus reuse of evaluated events. Copy its exact source
as `src/dedup.rs`; derive `src/combined.rs` by adding only the same initial sweep
operation. This is composition with a frozen component, not modification of the
independent mechanism or an unchanged rerun of a failing arm. The hold question
records this provenance. Remain within the original 75-minute / 15-CPU-minute
budget, with no second independent investigation or workstation run.

Run reference, dedup-only, combined1, combined2 and OpenCells in five alternating
rounds over all the same 44 blocks. Data go under `data/combined/`, never overwrite
the first screen. Every output must match Plain; exhaustive/guard/invalid checks
also cover both composed sweep counts. C+E and capacity/RSS accounting are the
same. Keep construction and emission separate, but judge complete paid cost.

Against the same #2927 reference, retain the original <=0.95 text/runs medians,
all five development pairs <1, and <=1.05 guard medians. To attribute a benefit
to adding sweeps after deduplication, separately require <=0.95 text median and
<=1.05 each guard median against dedup-only, with all five text pairs <1. Report
both comparisons and all controls, even if either fails. This is exploratory
composition on already seen fixtures; it is not held-out confirmation. Add an
explicit control-validity screen: reference and dedup-only max/min family total
spread must each be <=1.25 in every family, otherwise timing is UNRESOLVED even
if ratios pass. The stronger validity check cannot rehabilitate the first screen.
No fitted routing, unchanged retry, or transfer to an i9 claim is permitted.
