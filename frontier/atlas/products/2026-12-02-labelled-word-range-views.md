# Read a byte range of a composed word without expanding its prefix

**Operation:** `labelled-word-range-view`. **Disposition:** exact structural
operation, executable consumer and bounded finite checks. No consumer timing,
decoder speedup, corpus witness or online constructor price is established.

## Contract and concrete consumer

The existing [composition reference](2026-12-01-labelled-band-composition.md)
represents an emitted word as a shared binary concatenation DAG. Its full-word
expander and the [reverse consumer](2026-12-02-labelled-band-reversal.md) visit
the entire requested word. The new operation streams a half-open byte interval
`[lo, hi)` of one word in either direction. A descriptor keeps the root ID,
two original-word offsets and a direction flag. It creates no word nodes and
copies no leaf payload. The caller owns the unchanged arena for its lifetime.

The named use is the boundary fragment of an already composed labelled path:
emit only the output interval assigned to a consumer, including a clipped first
or last word. This supplies the word-level primitive; locating that path and its
output offset in the permutation remains a separate charged operation. For a
known path of k edges, the coordinate endpoint remains `p^k(x)` even if only part
of its output is requested. A byte offset does not determine a row when edge
words can have different lengths or be empty. No arbitrary-start decoder adapter
or parallel speedup follows from this receipt.

The arena must be the immutable, topologically ordered result of
`Words.intern(bytes)` and `Words.concat`, with exact lengths. Every concatenation
has two nonempty children; `concat` already eliminates empty children. Empty
roots and ranges are legal. Arbitrarily modified node arrays, wrong lengths,
cycles and externally serialized arenas are outside the trusted input contract;
validating those would be a separate paid pass. View constructors reject invalid
IDs, reversed/out-of-bounds ranges and noninteger offsets.

`subview(parent, a, b)` uses the parent's visible coordinates. A forward parent
maps to `[parent.lo+a, parent.lo+b)`; a reversed parent maps to
`[parent.hi-b, parent.hi-a)`. An additional reversal toggles the direction. Thus
nested slicing adds no descriptor chain or intermediate word. This is ordinary
substring semantics applied to the existing representation, not a novelty claim
for grammar-compressed string access.

## Algorithm and proof of the paid traversal bound

A stack frame records a node and its local interval. At a concatenation, compare
the interval with the left child's stored length, retain only intersecting
children, and translate the right interval by that length. Visit children in
forward or reverse order. At a leaf, index the requested bytes directly in the
appropriate direction; never slice the leaf into a new byte string.

Induction on node depth proves that each frame emits precisely its interval.
The child intervals partition that interval in output order, and reversal visits
the same partition in reverse order while reversing each leaf segment. This also
proves nested-view semantics. There is no permutation change: words are clipped,
not transitions. Fixed points, multicycle permutations and empty-labelled cycles
therefore need no termination assumption beyond the caller's finite path length.

Consider the unfolded occurrence tree, so repeated uses of one DAG node are
charged repeatedly. For a z-byte nonempty range and root depth h, partially
intersected nodes lie on at most two boundary paths, each of length at most h.
All remaining visited nodes form disjoint fully included binary subtrees. Every
leaf of these subtrees contributes at least one requested byte. Their total
node count is at most twice their total leaf count, hence at most `2z`. Boundary
leaf fragments add at most two occurrences. This gives the conservative frozen
bound `visits <= 4h + 2z + 1`; the stack has at most `h+1` frames. Empty requests
visit zero nodes. The operation uses `O(h+z)` word operations and `O(h)` scratch
under fixed-width IDs/offsets and unit-cost length arithmetic. It writes z bytes;
no output traffic is free. Python's arbitrarily large offsets have additional
integer arithmetic/storage costs, so the enormous-word fixture proves node
visitation and exactness, not constant-time arithmetic on those integers.

The normalization assumption matters: repeated unary chains caused by unpruned
empty children could force a depth cost for every emitted byte. This consumer
does not claim the same bound for that different representation. Balance also
matters: an unbalanced depth-h word may still require h visits for a three-byte
tail. Skipping an enormous logical prefix does not imply logarithmic access in
an unbalanced DAG.

## Storage and evidence

Under fewer than `2^32` word nodes and lengths/offsets below `2^64`, a packed
descriptor has 21 field bytes (4-byte ID, two 8-byte offsets, one flag), before
padding and the arena ownership reference. A traversal frame has 20 field
bytes under the same widths. Retained literal payload, DAG records, existing
length array, interning table and allocator costs remain fully charged. There
is no new dense row map or hidden expanded transcript. These are field counts,
not Python allocation measurements or an implemented packed layout.

The [registration](../../../research/permutation-product-probes/labelled-word-range-views/registration.md)
was committed before implementation and data at
`566d5cfae9aedf30f429ece857992bd59cf5b5b2`. The first executable is pinned at
`6a0cf227cbf32fed001c86ea7b6b96a76f6c65a0`, importing the existing composition
reference from baseline `460bed2c5f6de1b773fa58e0aeee76ccff84b551`.
[Raw results](../../../research/permutation-product-probes/labelled-word-range-views/data/finite.json)
have SHA-256 `de96c5862d173b2ec59f2a823ea6fba53893cf55c927da61630d2f22212046f4`.

- All permutations through n=4, labels from `{empty, a, bc}`, powers 0..4 and
  every start: 41,505 paths and 676,074 forward/reverse range queries passed.
- 500 seeded random DAGs: 10,000 range queries and 20,000 nested queries passed.
- A depth-4,096 doubling DAG uses 4,098 arena nodes for logical length `2^4097`.
  Seventeen-byte start/end queries each visit 4,112 occurrences; a middle query
  crossing the top split visits 8,204, in both directions, without expanding
  the word. A depth-4,096 skew tail visits 4,097 nodes for three bytes.
- Ten invalid range/ID fixtures are rejected. Empty words/ranges, a 100,000-byte
  leaf, node-count preservation and the frozen visit/stack bounds pass.
- The bounded checker used 3.30 seconds and 13,952 KiB peak RSS on this execution
  environment, below its 600-second/512-MiB budget. This is validation resource
  accounting, not a matched consumer benchmark.

Reproduce with `python3 research/permutation-product-probes/labelled-word-range-views/check.py`.
The [investigation log](../../../research/permutation-product-probes/labelled-word-range-views/investigation.md)
records the source digests and invocation. Existing negative decoder results and
frozen gates are unchanged. A distinct next implementation question, if a real
composition needs clipped words, is whether its actual word DAG is shallow
enough and whether paid boundary lookup plus this cursor beats expanding the
whole boundary words. No constructor or adoption obligation is created here.
