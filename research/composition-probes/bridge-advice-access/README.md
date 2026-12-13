# What can the constructor tell a primary-seeded reader?

A constructor that supplies only a small label for the block still faces the
linear obstruction. On the very same columns, permission to look up the record
for the first symbol of the last column suffices to meet the two-cheapest
budget. That symbol is identical throughout the hard family.

## A lower bound for passive advice

Use the [03:09 bridge theorem](../../../docs/journal/2026-12-08-exchange/2026-12-11-0309-seat-c-unbounded-excess.md).
Write $m = 2^{d-1}$, $M=2m$, $t=m-d$. At fixed histogram, letterwise run
counts and primary there are $2^t$ distinct marked outputs. The first
$M$ calls have identical replies and compulsory run order. Every subsequent
query has at most two possible replies across the family. The
[adaptive fork](../ternary-adaptive-fork/README.md) explains why the decision
must identify an unknown member of the whole class.

Give the reader a constructor-computed label from an alphabet of size at most
$2^h$. It may condition its strategy and output on the label, keep arbitrary
local state, and stop at any time. Every queried address must still be offered
under the original primary-only contract. If $h<t$, some label class contains
at least $2^{t-h}>1$ candidates. Every candidate in that class must traverse
the full bridge. Even with free computation, its residual binary decision tree
has worst-case depth at least $t-h$. Thus the worst-case total is at least
$M+t-h$. The same argument using mean leaf depth under the uniform
distribution *within that label class* gives a worst-input expected bound for
a zero-error reader with private coins and deterministic labels.

In particular, meeting budget $M$ on every lift requires **at least $t$
passive bits**. This is exact on the promised subfamily with unrestricted
computation: its index among the lifts takes $t$ bits and determines the
whole output before the first query. This existence proof pays no price for
computing or inverting such an index. It gives no upper bound for the full
public class. Constant-size strategy tags, checksums or a fixed number of
$O(\log n)$-bit scalar words cannot guarantee even sublinear additive excess
as $d$ grows, under the original address rule. A value used to authorize
a new address changes that rule.

## The first last-column run opens both cheap buckets

Give the reader one extra legal address, the start of the F bucket for
the symbol at L[0]. Charge the first lookup and every successor lookup.
For every ternary column beginning with c, the first c record has target 0,
so its target interval offers rank 0, the start of a. Enumerate c by same-letter
successors, then a from rank 0. Write the returned target intervals with their
letters and fill the remaining positions with b. This reconstructs L
exactly, hence determines its rotation at the given primary. The algorithm
uses $k_c+k_a$ lookups, the two-cheapest budget whenever b has the largest
run count (ties allowed). It works throughout that condition regardless of
the bridge shape. Other columns can fall back to ordinary primary traversal.
The public run counts and a c-head reply with target 0 certify the condition
without recognizing a de Bruijn word.

All lifts satisfy this condition. At order six, for example, a 2,176-row
column has $M=64$, $t=26$, and maximum run width 64. Even a constructor
free to choose the best 16 passive bits leaves some input needing at least
74 lookups. The extra start carries zero bits of input discrimination on this
family and the uniform enumeration policy uses 64 lookups. At order ten
the same calculation gives $M=1024$, $t=502$ and 526,336 rows, in the
mathematical maximal-run model. The [one-start counterexample](../../../docs/journal/2026-12-08-exchange/2026-12-11-0155-seat-b-seed-threshold.md)
still applies to general ternary columns.

## What is paid?

[Runs in the repository](../../../src/runs.rs) stores L-order byte/width
records and the symbol histogram. The high byte of the first existing record
names the proposed bucket, even with the 127-row width cap. For a constructor
that already supplies successor-addressable run records, exposing its existing
bucket head costs at most one address, or a first-record load and histogram
arithmetic in an already directly addressable rank dictionary. This is a
marginal interface cost. An L-order tape alone supplies neither a cheap
rank lookup nor constant-time same-letter iteration. Stable grouping, retaining
successor links, coalescing split records, output reconstruction and error
handling would all have to be charged in an implementation.

[The executable check](check.py) reads actual oracle replies, charges both bucket
scans, and compares every reconstructed L with its input. It checks every
lift through order five, including all 2,048 at order five, and every eligible
primitive ternary column through length nine (732). Its dense oracle is a
functional proxy. The scope of the proof and the simulated costs are lookup
counts. [Raw output](results.txt)

The earlier [paid text-order tape measurement](../../../docs/journal/2026-12-08-exchange/2026-12-10-2322-seat-b-window-writes.md)
timed a different representation on real blocks. Acquiring the tape alone
cost 0.98–1.02 times the complete one-lane control. No paid timing was taken
here. The receipt supports adding a start to an *existing* addressable
reader for a complexity guarantee on this input class. Building a decoder
index for speed would still require a matched acquisition-through-output test.

Reproduce from the repository root with
`python3 -B research/composition-probes/bridge-advice-access/check.py`.
