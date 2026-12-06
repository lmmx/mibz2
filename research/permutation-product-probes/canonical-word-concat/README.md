# Exact word equality without assuming cheap canonical concatenation

This probe supplies two exact byte-word operations for the labelled-band composition
contract: canonical dyadic word IDs, and demand-only equality of arbitrary
concatenation DAGs. The latter can coalesce adjacent equal-labelled translation
bands without constructing canonical words or emitting bytes. It does not make
string comparison or output free.

Run `python3 research/permutation-product-probes/canonical-word-concat/probe.py`.
Only Python's standard library is used. `Arena.cat` and `Arena.slice` require
canonical inputs; `Arena.raw` and `Arena.equal` accept arbitrary associations in
the same arena. IDs from distinct arenas cannot be compared. Internal range
comparison takes valid ranges; the public slice method checks its bounds.

## Exactness argument

A nonempty length-n word has one fixed shape: a byte at n=1; otherwise split at
the largest power of two strictly below n. A leaf's ID names its byte, and an
internal ID is interned by its exact ordered pair of children. Induction on n
shows that two canonical IDs agree if and only if their byte words agree.
Python hash collisions cannot certify equality: dictionary keys are compared
exactly. The operation is not a rolling-hash test.

Concatenation splits the combined word at that canonical boundary. The three
branches put the cut before, at, or after the left input's end and concatenate
only the crossing fragment. Slicing descends to the containing child or joins
two crossing fragments. Their recursive arguments are smaller, so induction
proves exact slices and canonical concatenation independently of association.

Demand equality first checks lengths, then skips a range immediately when both
ranges have the same node and offset. It descends ranges contained in a child,
splits a crossing comparison at the first operand's child boundary, and compares
the two smaller ranges. At length one it compares bytes. Memoization stores exact
(node, offset, node, offset, length) keys. This proves equality for every finite
acyclic DAG produced by `raw`, without constructing new word nodes. The reference
uses recursion; deeply skewed external grammars can hit Python's recursion limit.

`coalesce` merges only source-adjacent bands with identical displacement and equal
words. Every original row therefore keeps its destination and emitted word;
coordinate coverage and the permutation's cycles are unchanged. Any separate
first-return step count or stopping metadata must ALSO agree before merging;
this interface has no such field and does not manufacture a first-return map.

## Alignment is an actual construction cost

Canonical shape allows constant-time equality after canonicalization, but not
universally logarithmic concatenation. Consider a binary de Bruijn cycle of order
h, where h is a power of two. Its length is n=2^h, and all cyclic length-h words
are distinct. The canonical tree for its unrotated word has length-h blocks
starting at multiples of h. Rotate the word right by one byte. Its n/h length-h
blocks start at positions congruent to -1 modulo h in the old cycle. These blocks
are distinct from each other and from every old length-h block. Therefore their
canonical IDs must all be new, regardless of memoization or implementation.
The old DAG contains no other length-h nodes: all nodes arise from its fixed
aligned tree. Thus this family requires at least n/h = n/log2(n) new nodes.

The bound is for this canonical representation, with only the old word DAG and
byte leaves initially available. It is not a lower bound for general grammar
concatenation, string equality, all compressed representations, or the decoder.
The raw-DAG `raw` operation still concatenates in one interning operation.

Finite binary checks give exactly 2, 4, 32 and 4,096 new reachable length-h nodes
for h=2,4,8,16 (n=4,16,256,65,536). A separate 256-symbol order-2 de Bruijn cycle
at n=65,536 makes all 65,535 internal nodes of its shifted canonical tree new.
That stronger linear-sized byte witness is finite, not the asymptotic proof.

## Counted costs and the demand-only alternative

At n=65,536, after building the input and an aligned doubling control:

| word family | aligned new nodes | shift allocations | final shifted internal nodes | new final nodes | concat/slice cache records | demand comparison calls / cache records |
|---|---:|---:|---:|---:|---:|---:|
| homogeneous | 1 | 15 | 16 | 0 | 93 | 273 / 136 |
| period two | 1 | 31 | 16 | 16 | 93 | 273 / 136 |
| distinct byte pairs | 1 | 98,302 | 65,535 | 65,535 | 294,891 | 131,071 / 65,535 |

Shift allocations include prefix-slice intermediates; every retained arena node
and both memo tables remain charged. The unique-pair arena contains 163,839
internal nodes after the comparison, not merely the 65,535 final nodes. None of
these counts is a packed byte total: Python objects, tuple keys, dictionary
capacity, integer lengths, recursion stacks and leaves add memory. Caches are
not automatically reclaimed. Raw comparison allocates no new *word nodes* but
does allocate its listed comparison records; the shift target in that comparison
is already constructed and its cost is not attributed to the comparator.

For the period-two word of length 2^40, shifting uses 79 new nodes and the complete
arena retains 120 internal nodes. Demand comparison of differently associated
forms takes 1,641 calls and 820 cache records without expanding the trillion-byte
word. This demonstrates useful reuse, not a worst-case logarithmic guarantee:
the distinct-pair equality case visits every byte. The comparison's cost is the
number of visited normalized range pairs, including descent and key lookup.

The exact operation closes the original receipt's semantic-ID caveat and supplies
a conservative coalescer. A caller can use cheap identical-ID tests first and
invoke demand equality only at candidate band joins. Its benefit depends on actual
repeated grammar structure and how many cuts disappear. No real-block consumer
speedup, constructor budget, output-traffic reduction, or adoption follows here.

## Evidence and limits

Registration commit: `623a615f`; initial implementation: `310be8ce`; accounting
refinement: `eaaa313f`; binary-family implementation: `12771ddf` (full commits in
git history). Baseline source: `19feff7eb3922a18e655d4e14b1837cd06a3a41e`.
All three raw outputs are retained: `results-first.json`, `results-accounting.json`
and `results.json`. Final results SHA-256:
`637552a6cf7f98180b127cfd40ea6f25e5542f796b75c15b57de56704aff1ea7`.

Checks pass: all 129,959 binary parenthesizations through length eight (511 words),
510 unequal binary cases, 1,000 seeded random byte cases with both comparison
orientations and final-byte mismatches, 5,000 slices, 1,000 paired-band consumers,
four invalid bounds, the counted alignment families and symbolic huge-word case.
The final run took 4.95 seconds and 150,072 KiB maximum RSS, solely budget evidence
under the frozen 120-second/512-MiB cap; the shared VM is not a timing comparison.
No native decoder, corruption behavior, production Rust or unsafe code is changed.

The next discriminating use is to apply demand-only equality to existing band
composition joins and count cuts removed versus visited pairs and cache bytes.
This is available to existing composition/constructor work and creates no new
claim or workstation obligation. Periodic reuse remains viable; universal cheap
canonical concatenation is ruled out in the specified model.
