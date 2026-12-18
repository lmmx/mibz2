# AT-1: a compressed weighted-list embedding

Investigation: `permutation-product-discovery--at1-weighted-list-embedding`.
Source question: item 3 of
[`2026-12-10-placement-claude.md`](../../../docs/journal/2026-12-08-exchange/2026-12-10-placement-claude.md),
pinned at `7ac0be045a254e1d841058fc85403c3c0526ded6`.

## Prospective boundary (10 December 2026)

Question: can arbitrary positive weighted lists be encoded in run records and a
primary row without first computing their ranks, such that selected run-head SA
values recover weighted ranks? Distinguish the construction theorem from the
pointer-model lower-bound inference, fixed from growing alphabet, and total
preprocessing work from query work/dependency depth.

Decision rule: exhibit a compressed encoder and prove its invariant, or retain a
counterexample. Differentially compare its BWT to rotation sorting and scalar psi
SA. Enumerate cyclic node orders on 2..5 labelled nodes with weights 1..3; test
all choices of primary node, all designated nonzero-row node heads, and the
published `abcabcxabcabcy` trace. Large weights may exercise the compressed encoder
only; never expand them. Budget: 90 minutes, stdlib Python, no workstation runs,
no production edits. This does not own the contraction, marked-position adapter,
true-match-boundary, selected-set discovery, Open-strip or Wikidata investigations.

Closest prior evidence is the pinned placement question itself: it proposes a
weighted-list reduction but supplies none. `frontier.py evidence 'weighted list'
'list-ranking'` found its two discussion passages; `--source dead-ends 'list rank'`
found no scoped failure. Neither search establishes novelty outside this repo.

## Result: exact weighted rank, at most three runs per node

Let the input be a promised well-formed weighted list of `m >= 2` nodes, stored
in an array indexed by arbitrary labels `0..m-1`, with positive integer weights
`w_i` and a known first node `s`. Close its last successor to `s`; let `p(i)` be
the inverse successor. No labels need follow list order. Use the ordered alphabet

```
a_0 < a_1 < ... < a_(m-1) < d_0 < ... < d_(m-1).
```

Replace node `i` by the block `a_i` when `w_i=1`, and by
`a_i^(w_i-1) d_i` otherwise. Concatenate blocks in list order, starting at `s`.
The resulting cyclic text has length `n = sum_i w_i`. Every block has a terminal
symbol `t_i` occurring exactly once (`a_i` for weight one, `d_i` otherwise), so
the text is primitive. Its alphabet has between `m` and `2m` symbols.

**Compressed construction, without constructing that text or its ranks.** In
increasing node-label order append the following pieces to the last column:

```
for each i:       t_p(i), a_i^max(w_i-2, 0)
then for w_i>1:   a_i                         (in increasing i order)
```

Discard empty pieces and merge adjacent equal letters. The start row of the
`a_i` first-column group is

```
b_i = sum_(j<i) max(1, w_j-1).
```

Return these run records and primary row `x_0=b_s`. This construction needs an
inverse-permutation scan, a prefix scan in *label order*, and at most `3m` run
emissions. It never follows the text-order successor list. It uses `O(m)` storage
and word operations, with `O(log n)`-bit weights/coordinates. Single-cycle input
validation, if required rather than promised, is separate: the provided validator
uses `m` dependent successor hops. Python's arbitrary-precision arithmetic is not
a claim of constant bit cost for unbounded integers.

**Why the last column is correct.** All rotations beginning with `a_i` are one
lexicographic group. For `w_i>1`, an earlier block position has more leading
`a_i` before `d_i>a_i`, so it sorts earlier. The first rotation in the group is
the node start, preceded by `t_p(i)`; every other rotation in that group is
preceded by `a_i`. For `w_i=1` the group has only its node start. The remaining
rotations begin with unique `d_i`; their order is by `i`, and their predecessor
letter is `a_i`. These are precisely the emitted pieces.

**Why every node start is a run head.** `b_0=0` is a head by convention. Before
`b_i` for `i>0`, the last letter of the preceding `a_(i-1)` group is either
`t_p(i-1)` (if `w_(i-1)<=2`), or `a_(i-1)` (if `w_(i-1)>=3`). In the first case
it differs from `t_p(i)` because `p` is a permutation and the `t` symbols are
unique. In the second case `a_(i-1)` cannot be any terminal symbol: that node has
weight at least three and uses `d_(i-1)`. Thus `L[b_i-1] != L[b_i]`.

Consequently, for every node `i`,

```
SA[b_i] = sum of weights before i in the input list.
```

A designated nonfirst node can be relabelled to any positive label, ensuring
`b_i>0` as required by the selected-head contract. Relabelling and the computation
of `b_i` do not require weighted ranks. The first node's rank is already zero.
The distinct node-start heads give `m <= r <= 3m`. The BWT does **not** generally have exactly `m` runs or
one Phi-chain per original node; the designated head is not guaranteed to be a
long chain selected by a length threshold. The construction is a constant-size reduction
of the position query, not an identity between the input list and the phrase list.

The first paper variant used blocks `a_i^(2w_i-1)d_i` and returned twice the rank.
Omitting delimiters at weight one and shortening the other blocks removes that
scale factor. Only the final exact-rank variant is measured in `results.json`.

## What this proves about placement, and what it does not

This supplies the construction requested by AT-1 item 3 in the **growing alphabet,
explicit array-of-records model**, with `O(m)` rank-free construction and `r<=3m`.
An algorithm for absolute SA at the designated head could therefore answer the
weighted-list rank by composing with this encoder. It does not yet supply a
fixed-byte-alphabet asymptotic reduction: directly using byte values limits this
construction to at most 128 nodes in its general form. No binary recoding with
`O(m)` run preservation is proved here.

Nor does this construction by itself prove `Omega(r)` **dependent steps** for the
AT-1 interface. That inference needs a computational model and a lower bound for
the *same* list input access. Three distinctions matter:

- A head-only successor oracle, initially exposing only the first node, forces
  following the list to reach a distant node. Our encoder instead receives an
  explicit array of all node records. Its predecessor construction uses that
  stronger access; a reduction cannot silently replace one access model by the
  other.
- `O(r)` preprocessing is expressly allowed and charged in the placement note.
  A linear traversal can precompute every weighted rank, followed by constant-time
  selected queries. Thus a per-query linear lower bound after such preprocessing
  is false. A total-work lower bound would be compatible with it.
- Work and parallel dependency depth differ. For example, pointer doubling on all
  explicit list records computes ranks in `O(log m)` synchronous rounds with
  `O(m log m)` work. It is not an under-budget algorithm, but it precludes deriving
  a linear *parallel span* bound from realizability alone. The ordinary sequential
  traversal's `m` pointer hops remain an upper bound for that implementation.

The pending sharp question is therefore a fixed-alphabet, explicit-run,
preprocessing-aware work/dependency lower bound. No claim is made that the
`0.8r` acquisition budget is met or impossible, or that a position-query engine
answers chain-successor queries. Positions can recover a successor only after
marks have been arranged in orbit order and consecutive distances computed;
that additional work must be charged.

## Executable checks and exact journal result

Run from the repository root:

```sh
python3 research/permutation-product-probes/at1-weighted-list-embedding/check.py
```

`results.json` is the exact output. It enumerates each cyclic order once with node
zero fixed, each vector of weights `1..3`, and every primary node. All cases compare
the compressed construction with independent explicit rotation sorting, then
compare every scalar psi-derived SA and every node-start rank. Scalar contract
output also includes `(ell, next, source_head, source_offset, SA)` for every head;
source-row membership obeys `SA[b-1] = (SA[h]+j) mod n` in cyclic coordinates.
It is an `O(n)` oracle, not a fast acquisition proposal.

| Nodes | Cyclic-order/weight/primary cases | Maximum BWT runs |
| --- | ---: | ---: |
| 2 | 18 | 6 |
| 3 | 162 | 9 |
| 4 | 1,944 | 12 |
| 5 | 29,160 | 15 |
| **Total** | **31,284** | |

The large-weight check constructs only run records for weights
`[10^30,1,10^30+1]`: `n=2*10^30+2`, seven runs. It performs no spelling,
rotation sorting or scalar-psi expansion. This separates compressed construction
from the deliberately expanded small-case oracle.

For `abcabcxabcabcy`, the run-input scalar check returns
`(ell,next,h,j,SA)=(7,0,0,0,7)` at selected head 1. Its span is `abcabcy`; the
source span at zero is `abcabcx`; the true cyclic match is **six**, not seven.
The oracle pays 14 row builds, 14 primary-orbit steps, and 14 chain-membership
steps separately. This check preserves the endpoint distinction; it is not a
second true-match-boundary investigation.

For custom weighted lists use `--input FILE` with JSON keys `weights`,
`successor`, `start`. It emits compressed records and separately reports the
single-cycle/rank validator's `m` dependent hops. For a direct run-input oracle
use `--runs FILE` with `runs`, `primary`, `selected`, for example
`{"runs":[["y",1],["x",1],["c",2],["a",4],["b",4],["c",2]],"primary":0,"selected":[1]}`.
The latter materializes the whole block and reports that preprocessing explicitly.
It neither implements nor prices Open strip elimination, direct gap contraction,
or the marked-position adapter; those are distinct concurrent investigations.
