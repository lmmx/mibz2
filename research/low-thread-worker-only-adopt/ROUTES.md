# Why dispatch can change the amount of work

Prospective, 23 December 2026. Diagnostic within the two- and three-worker
transfer of #3402. On the two registered implementations count the eager
slot pairs, Open strips and retained rows induced by the same marked column.
Test whether the eager slot count and strip count suffice to infer the
number of Open link and spelling visits. Use the cost-map census on the
pinned x1 sample (repeated four times for x4), first, middle and last
distinct windows and the five cost-map controls. Check the structural
identity, actual dispatch of each run block and byte equality. No change
to decoder inputs, no timing or model refit. One local census plus repairs
and proof, at most 40 minutes. Fail on any discrepancy. Only the frozen
adoption registration decides transfer.

## What the two workers actually replace

On the repeated sample, 196 of 233 Open blocks replace a successful eager
Cells inversion. In the three distinct windows, **all 115 Open blocks replace
Segmented**. So the original two-thread result cannot simply be extrapolated
to the distinct workload. Even on the repeated sample there are two treatments.

| Candidate Open blocks | Blocks | Decoded bytes | First rows/B | Further rows/B | Total retained/B |
|---|---:|---:|---:|---:|---:|
| Repeated sample, once | 233 | 209,691,304 | .06861 | .05809 | .12670 |
| Of these, from Cells | 196 | 176,391,605 | .05923 | .05414 | .11337 |
| Of these, from Segmented | 37 | 33,299,699 | .11828 | .07902 | .19729 |
| Distinct windows, from Segmented | 115 | 103,499,526 | .13613 | .09697 | .23310 |

The retention ratio is 1.84 across all Open admissions and **1.18 within
the common Segmented-to-Open route**. About 63.5% of the absolute gap
(.06752 of .10640 retained rows per byte) comes from more first rows.
The rest comes from additional rows inside retained pieces. Among all Open
admissions, the 10th, 50th and 90th percentiles of per-block retained rows
per decoded byte are .0975, .1133, .1877 on the repeated sample and .2198,
.2334, .2490 in the distinct windows (linear interpolation between order
statistics). This is a window description. It estimates neither full-file
prevalence nor a hardware effect.

[The grouped counts](routes.csv) separate all routes, including rows
that do not enter Open. For example, the first 48 distinct blocks include
12 run-route fallbacks from both kernels with 3.60 MB decoded. All 22
guard blocks kept their route, either column or Segmented. The comparison
includes the extra one-byte fixture used in the 4–7 worker study. A shared
fallback still pays admission and possibly an unsuccessful construction.
The transfer run must measure those costs and the changed memory footprint.

## Two implementations, one marked partition

Consider the coalesced runs of the last BWT column and its primary row.
Let `K` count the pieces after splitting that row out as a singleton.
[Cells::slots](../../src/cells.rs) installs one 20-byte top slot and one
8-byte bottom slot per piece when admitted. Thus the 196 successful eager
blocks above have 11,090,867 slot pairs, 310,544,276 bytes of slot extents
summed over blocks. This whole allocation layout disappears in the Open
arm. The sum is neither peak RSS nor a count of cache-line transfers.

Classify each **original** run by width at most 16 or greater. Open keeps
the thin runs and the primary singleton, and uses the remaining thick pieces
as strips, even for a short flank next to the marker. Write `S` for strips,
`M` for retained rows, and `J` for adjacent pairs within a thin run still
joined after the marker split. A thin piece of width w contributes one first
row and w−1 joined rows. The thick-run singleton contributes one first row.
The other thick pieces are exactly the strips. Hence

    M = (K − S) + J.

[Marked.lean](Marked.lean) proves this by cases and addition, then links it
to [Cost.lean](../lean-bwt/LeanBwt/Cost.lean). For the auxiliary interval
exchange with S strips and G gap terminals, the second identity follows
from step-kind conservation and the change in piece count.

    steps + M + finalNodes = K + J + G + botWins + topWins.

The separate chase theorem requires a represented single cycle with positive
words and the stated retained width. It does not apply that assumption to
the auxiliary zero-word gaps. Both identities match all 233 Open rows in
the existing block-costs trace, including the recorded tour lengths. No
equivalence proof of the Rust constructors or assertion about periodic
tour lengths is implicit here.

A useful certificate for the old route follows for free in the analysis.
Each maximal run needs at least one packed record. The primary split adds
at most two pieces. Whenever 10(K−2) ≥ n, the eager density test must
therefore refuse. This certifies 114 of 115 distinct Open blocks and 31 of
37 repeated Open blocks that used Segmented. It is sufficient only. The
decoder already has the stronger exact record count before splitting.

**Counterexample.** For a = 2 or 16, take the column of a ones followed
by 37−a zeros, primary row zero. LF adds 37−a modulo 37, a single cycle.
Both columns have two runs, one strip, three eager slots per order and
two packed records, yet M is respectively 2 and 16. The Lean example
evaluates the count and `routes.py` verifies both BWT encodings with
the shared oracle. These are mathematical witnesses, not claims of
successful admission at n = 37.

## What is charged

The diagnostic traverses the records once more for each run block (linear
time, constant counters). It invokes both owned-worker paths, including
settlement and CRC checks, and compares decoded bytes. No part of this
analysis runs inside the candidate. A future dispatch that computed the
identity separately would owe a full coalescing pass over the records.
The proposal instead changes the existing worker-count predicate and uses
the existing admission checks. All new Open construction, fallback, chase
and spelling remain in the timed candidate.

Replay applies `CostPlanner`'s existing 1T and 10T streaming prices to the
same x4 Open chase count. Of 132.961 and 147.745 ms of modelled CPU work
respectively, linear attribution assigns 60.961 and 67.740 ms to J.
These terms are already in the totals. They are not savings, and neither
mode prices the 2/3-worker comparison. The model has no matched eager Cells
price in those modes. Keep the original primary Wikidata wall test and
guardrails in [ADOPTION.md](ADOPTION.md), with no corpus-specific dispatch.

## Reproduce

At the candidate sources in ADOPTION.md, Rust 1.99.1 with default features
plus `trace`, use the files identified by `bench/wikidata.json` and
`bench/wikidata-distinct.json`. The three distinct windows use zero-based
block ranges [0,48), [1742,1790), [3484,3532). The reader scans through the
file to locate them. The extra fixture is the 5 MB repeated-byte file in
`research/composition-probes/middle-workers-open`. The other controls come
from the cost-map scanner. The published [blocks.csv](blocks.csv) fields
are sample, index, run path, eager success, Open success, n, decoded bytes,
K, S, M, J. K/S/M/J are structural counts, hypothetical for refused paths,
and zero placeholders on column paths.

```sh
cd research/lean-bwt
lake build LeanBwt.Cost
lake env lean ../low-thread-worker-only-adopt/Marked.lean
cd ../..
d=research/low-thread-worker-only-adopt
python3 "$d/routes.py" --replay | diff - "$d/routes.csv"
# With both pinned Wikidata inputs present under corpora/
python3 "$d/routes.py" | diff - "$d/routes.csv"
cmp target/worker-routes/blocks.csv "$d/blocks.csv"
```
