# AT-1: discovering the selected set is a separate operation

Investigation: `grothendieckian-synthesis--at1-threshold-selection`.
Mechanism: `phi-chain-threshold-selection-cost`.
Base: `25fc9cc836bc161f1e0b6cbdb12d12374c721138`.
Question source: `7ac0be045:docs/journal/2026-12-08-exchange/2026-12-10-placement-claude.md`, item 2.

## Frozen scope and decision rule (before running the checker)

Compare a supplied set S with discovering S = {b > 0: ell(b) >= L}
by bounded scalar walks, then resuming the selected walks to their next
heads. Count run-index construction, classification, selected continuation,
short-chain steps, source membership and absolute placement separately.
The falsifier is any mismatch against a scalar psi lap / explicit cyclic SA,
or any threshold for which the measured classification plus continuation
differs from the sum of candidate chain lengths. Check all primitive binary
words through length 14 and ternary words through length 9, all thresholds
1..n+1; preserve aggregate counts and the required abcabcxabcabcy trace.
Budget: 45 minutes local Python/proof work; no workstation or production edits.
This proves a scope-limited identity for scalar filtering, not a lower bound
on interval contraction or a decoder speed result. Literal uniform little-o
is examined separately through explicit output size.

Prior work: the 09:09 long-copy exchange distinguishes selection/placement;
the 09:22 placement exchange specifies supplied S but then asks for a
length-selected S. The run-native Open selective contraction result at
`research/composition-probes/open-selective-contraction/RESULTS.md` already
charges discovery and rejects its own trigram hybrid; this contribution uses
Phi-chain first-return semantics and does not reopen that performance verdict.
Other scoped STOPs listed by programme acquisition concern geometry/word
construction and clock-fibre or Cells kernels, none used here.

## Result: exact filtering identity, not a contraction lower bound

Let H be all BWT run starts including row 0, and C = H minus {0} the
eligible copy heads. For a primitive BWT, psi is one cycle. Cutting that
cycle before H partitions it into disjoint chains. Write ell(b) for the
number of psi edges to the next head N(b). Then

    sum(b in H) ell(b) = n,
    M := sum(b in C) ell(b) = n - ell(0).

The usual gap stopping condition is equivalent: for y = psi(x), y is a
nonzero run interior exactly when LF(y-1) = LF(y)-1, hence
psi(x-1) = y-1. Boundary y=0 is stopped separately. Therefore first-return
to H has exactly the gap-chain lengths, without assuming text positions.

To discover S_L, walk each candidate until either a head is reached or
L-1 edges have been traversed. Reaching a head declares a short chain;
otherwise the chain is selected and its saved cursor can be resumed.
For each b, classification takes min(ell(b), L-1) edges. A selected
chain's continuation takes ell(b)-(L-1) edges; a short chain takes zero
continuation edges. Summing proves

    D(L) = sum(b in C) min(ell(b), L-1)
    E(L) = sum(b in S_L) (ell(b)-L+1)
    D(L) + E(L) = M = n - ell(0).

The exact work spent resolving short chains is

    Q(L) = sum(b in C, ell(b)<L) ell(b).

Thus supplied S costs sum of selected lengths for scalar next-head
queries, while discovering S then returning the same endpoints costs
exactly Q(L) more. Stopping early and resuming saves *repeated* selected
prefix work, but does not save a single candidate-chain edge over one
complete partition walk. At L>max ell the endpoint output is empty and
classification still pays M. This last statement is about this scalar
algorithm, not a universal empty-output lower bound.

A run-native index is sufficient. The checker makes symbol totals,
constructs LF translation intervals, and groups them by symbol for psi.
Preprocessing is O(r + sigma log sigma) time and O(r+sigma) words (linear
in r for the fixed byte alphabet). Each psi/LF query uses binary search,
so edge counts omit O(log r) comparisons per query. The threshold routine
uses O(r) saved/output records; the implementation finishes each chain
immediately rather than allocating all saved cursors. Independent chains
can be interleaved: summed link counts are not parallel critical-path time.

Source membership is another charge: from b-1, following LF until a head
returns (h,j) with psi^j(h)=b-1. Absolute samples obey
SA[b-1]=(SA[h]+j) mod n; the modulus matters if the primary cut lies
inside that cyclic chain. Its j dependent steps need not belong to a
selected chain. This checker reports those steps separately and checks
against complete chain membership. SA values are supplied by the separately
charged validation lap, **not** inferred from an endpoint query. A position
oracle would require an additional predecessor/ordering adapter to produce
N; a thick-strip elimination count likewise is not yet a count for these
endpoint and membership outputs. The marked-position and Open-strip
investigations provide their own constructors and measurements; none is
silently substituted here.

## Why the literal uniform little-o statement needs a regime

Item 2 asks for o(sum of selected lengths + r). This cannot hold uniformly
for explicit per-head output. At L=1 all r-1 candidate heads are selected,
so writing their answers alone costs Omega(r). For a word of n distinct
symbols, r=n and every chain has length 1, making the denominator 2r-1.
Its ratio to the output cost is bounded, not tending to infinity.

The obstruction also exists over a fixed binary alphabet. There are at
least (2^n - 2^(n/2+1))/n primitive binary necklaces. Their cyclic BWTs
are distinct. Binary columns with at most n/4 runs number at most
2 sum(k<=n/4) binomial(n-1,k-1) = 2^(H_2(1/4)n+O(log n)), where
H_2(1/4)<1. Thus for all sufficiently large n some primitive binary BWT
has r>n/4. At L=1, sum of selected lengths+r <= n+r <5r, while explicit
output has r-1 records. Again little-o is impossible.

This does **not** refute selective acceleration when L grows and the
selected mass dominates r. A precise useful target is O(r)+o(selected
mass), or a charged O(r) preprocessing phase plus output-sensitive query
work under an explicit long-chain regime. Nor does this prove Omega(r)
dependent gathers: scanning run records and writing output may be sequential
streaming work. Input acquisition, output writes, query count and chain
serialization must remain separate ledgers.

## Exact finite evidence

`python3 research/synthesis/at1-threshold-selection/check.py --exhaustive`
reproduces `exhaustive.json`. All primitive words, not necklaces, are
included (rotations exercise the primary-row input). All thresholds 1..n+1
are checked. There are zero failures.

| alphabet / maximum n | primitive words | threshold cases | classification | selected continuation | total | steps in short chains |
|---|---:|---:|---:|---:|---:|---:|
| binary / 14 | 32,476 | 455,032 | 4,685,014 | 843,158 | 5,528,172 | 4,231,936 |
| ternary / 9 | 29,361 | 279,144 | 1,762,068 | 354,894 | 2,116,962 | 1,627,596 |

With S supplied, next-head steps sum to 1,296,236 and 489,366 respectively.
The differences are exactly the short-chain columns, as predicted.
Every (ell,N,h,j) is checked against the full chain partition, every SA
against sorting cyclic rotations, and the decoded primary lap against
the input. No measured wall-time, full-induction count, or Wikidata claim
is made by this finite combinatorial check.

For `abcabcxabcabcy`, `check.py` produces `trace.json` (n=14,r=6,primary=0).
The anchor chain has length 1, so filtering plus endpoints always costs 13:

| L | selected heads | classification | continuation | short-chain steps | supplied-S endpoint steps |
|---:|---|---:|---:|---:|---:|
| 1 | 1,2,4,8,12 | 0 | 13 | 0 | 13 |
| 2 | 1,2 | 5 | 8 | 3 | 10 |
| 3 | 1,2 | 7 | 6 | 3 | 10 |
| 4 | 1 | 9 | 4 | 6 | 7 |
| 7 | 1 | 12 | 1 | 6 | 7 |
| 8 | empty | 13 | 0 | 13 | 0 |

At head 1 the full answer is (ell,N,h,j,SA)=(7,0,0,0,7), but
its true match with source position 0 is **six** bytes, `abcabc`.
The seventh byte at destination is `y` versus source `x`. A chain span
is not a seven-byte copy certificate. This test checks that correction
without redefining the chain-length query.

Custom run input is accepted with `--input input.json`; `selected` may be
supplied independently of `threshold`. Invalid widths, adjacent equal runs,
out-of-range primary, non-head selection and nonprimitive psi cycles are
rejected. Symbols must share an ordering, as byte values or characters do.
The validation-only dense lap and all-chain partition cost n steps each
and O(n) space, explicitly outside the candidate's O(r) index/storage.

Next useful action: apply an actual compressed first-return constructor to
both *supplied S* and *discover S_L* modes, expose the touched short-chain
mass and retained boundary count, and test the long-chain regime after
paying preprocessing. The general compressed selectivity question remains
open; this result removes a false scalar saving and an ill-quantified
uniform target, not the constructive opportunity.
