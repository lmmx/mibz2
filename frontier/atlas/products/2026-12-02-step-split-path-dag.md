# Recover interior coordinates by splitting a step-counted path DAG

**Operation:** `labelled-path-dag-step-split`. **Disposition:** exact reference
operation and scoped information-loss counterexample. No decoder speed claim,
constructor record, packed-space claim or current valuation.

## What an ordinary return word has forgotten

Consider the two original-coordinate permutations on three rows:

- `0 -> 1 -> 2 -> 0`, with departing labels `a`, `b`, `c`;
- `0 -> 2 -> 1 -> 0`, with departing labels at rows 0, 1, 2 equal to `a`, `c`, `b`.

Both first-return maps on anchor set `{0}` contain the same edge: destination
0, return length 3, and emitted word `abc`. Their first intermediate rows are
respectively 1 and 2. Therefore no operation using only that contracted map,
step count and emitted word can always recover an interior original coordinate.
Even a canonical byte-word identifier cannot restore this lost information.
This is a counterexample in the stated representation model, not a lower bound
on all compressed permutations. Keeping original navigation or path provenance
escapes it; those costs must be charged.

## The added operation and its preconditions

[paths.py](../../../research/permutation-product-probes/step-split-path-dag/paths.py)
retains a DAG of translation paths. A leaf is one original transition with an
integer displacement and a finite departing byte label. An internal node is
ordered concatenation. Each node stores original step count, total displacement,
byte-word ID in a shared arena, byte count, height and two child IDs (none for a
leaf). The empty identity has zero steps. A zero-displacement, empty-labelled
**positive-length** cycle remains distinct from it.

For a path P of s original steps, `split(P,k)` for `0 <= k <= s` returns L and R
with the same ordered original transitions as P, `steps(L)=k` and
`steps(R)=s-k`. From original coordinate x, its exact midpoint is `x+delta(L)`.
The operation reads summaries and shares untouched subpaths. It neither expands
bytes nor queries a permutation row. Handles are local to one arena; arbitrary
mutation of node arrays and dictionaries is outside the API's contract.

A path is not independently a certificate that its transitions belong to a
particular permutation. Its use on a band requires that the entire path be valid
for every source row in that band, with the supplied constant labels. The adapter
reuses the existing [selective first-return reference](../../../research/labelled-interval-contracts/README.md)
and its sparse Band/Domain vocabulary: base bands carry one-step path handles,
and the existing constructor's concatenations retain the intermediate geometry.
There is no copied second first-return algorithm. The dense row adapter is an
explicit fixture cost, not a claimed run-space constructor. Existing reference
work counters still count their own base edges, not a new general weighted cost.

`BudgetWalker` is a real consumer of these certified return bands. It takes a
retained start and an original-step budget, skips whole return edges, then splits
the last edge when necessary. It returns the exact endpoint and an ordered path
handle for its output. Positive step counts guarantee progress even when all
labels are empty. A partial endpoint can lie outside the retained domain: the
caller must keep the suffix from `split`, use original navigation, or separately
refine the directory before resuming there. Locating an arbitrary new anchor's
step offset, arbitrary-row entry, and splicing refined return bands are not
provided by this operation. For one-byte source labels, step and output-byte
budgets coincide; after variable-length label composition they need not.

## Proof and costs

At a concatenation P=A.B with `steps(A)=a`, a cut k<a descends into A and appends
B to the returned suffix; k>a descends into B with k-a and prepends A to the
prefix; k=a returns A and B directly. End cuts return the identity and original
path. Induction on DAG height proves the ordered-path equality. Displacements
add under translation composition, so the same induction gives the midpoint
and endpoint equations, independently of emitted word length.

Only one child is descended per level. An iterative stack rebuilds the boundary
spine with at most h concatenations, at most h new path nodes and at most h new
word nodes for input height h. All leaf payloads and unaffected subpaths are
shared; no bytes are copied. Time is O(h) arena operations with expected hash
lookup, and transient stack is O(h). This is not a worst-case hash-table bound;
integer arithmetic/storage is charged by bit width, not assumed constant for
unbounded counts. It is also **not O(log s) without a balancing premise**. The
skew 5,000-step witness visits 4,999 nodes when cut after one step, without Python
recursion. No balancing algorithm is claimed.

The full retained representation pays both path and byte-word arenas, their
hash dictionaries, literal bytes, band records, the start directory, all
intermediate construction and split nodes, and Python object overhead. The
reference retains nodes rather than collecting unreachable intermediates.
Path equality is structural; equal byte strings or equal net displacements need
not share a path ID. Keeping geometry may reduce sharing substantially compared
with a byte-word-only DAG. No universal compression advantage follows.

A budgeted query costs O(e log B + h) directory/split operations for e visited
return edges, B directory bands and one final split, plus O(e) output-path
concatenations and their storage. This consumer does not exponentiate repeated
full return edges. Expanding the resulting word still pays every emitted byte
and visited DAG occurrence. The large witness below tests the split primitive,
not sublinear materialisation of its exponentially long output.

## Reproducible evidence

Pre-data contract: `35956780`,
[INVESTIGATION.md](../../../research/permutation-product-probes/step-split-path-dag/INVESTIGATION.md).
[check.py](../../../research/permutation-product-probes/step-split-path-dag/check.py)
compares against independent dense walks, with seed 20261202; the retained
[data/finite.json](../../../research/permutation-product-probes/step-split-path-dag/data/finite.json)
pins all five source inputs by SHA-256.

- All permutations through n=5 and all nonempty anchor sets: 4,129 cases,
  113,059 exact budget queries and 27,218 exact cuts, including multicycles,
  fixed points, empty and multibyte labels.
- 500 seeded sparse-coordinate cases through n=40: 282,348 exact budget queries
  and 14,538 cuts. Endpoints, ordered labels, original events, step counts,
  prefix/suffix recomposition and height/allocation bounds all agree.
- 16 malformed-ID/count/directory cases reject. The tests do not claim to
  validate externally corrupted internal DAG storage.
- A three-step cycle doubled 60 times represents `3*2^60` original transitions
  using 66 path nodes and 66 shared-word nodes, including identities. A cut at
  `3*2^59+1` visits 62 nodes and adds 61 path/word nodes; no long word is expanded.
  Endpoint, lengths and 31-byte samples agree with the independent periodic
  formula. This is a structured repetition witness, not real-block compression.
- The witness's additional Python-tracked retained allocations are 17,416 bytes
  before the split and 34,336 afterward, with peak 34,392 during it. Tracemalloc
  starts before arena construction but after imports, and ends before sample
  expansion; these are scoped tracked allocations, not total process RSS or
  packed representation sizes. The whole checker took 13.84 CPU seconds and
  16,484 KiB Linux maximum RSS on the recorded environment. No timing comparison
  or adoption threshold is inferred.

**Next usable connection:** a constructor that already retains certified path
concatenations can use this operation for a supplied original-step cut and an
exact partial-edge consumer. It must price the added geometry and retained DAG
against original-navigation fallback. Anchor-location search and a paid decoder
composition remain separate uncertainties; no new mandatory follow-on is opened.
