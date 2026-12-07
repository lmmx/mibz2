# Frozen question: byte ranges of labelled word DAGs

Claim: permutation-product-discovery--labelled-word-range-views

Baseline: 460bed2c5f6de1b773fa58e0aeee76ccff84b551. Primary sources are
`frontier/atlas/products/2026-12-01-labelled-band-composition.md` and
`frontier/atlas/products/2026-12-02-labelled-band-reversal.md`, and their existing
Python `Words`, composition, and reversal references. This investigation changes
none of those implementations.

Question: can an output-byte interval of a composed word be consumed forward or
backward without expanding its skipped prefix or suffix, copying leaf payload,
or growing the word arena? The named consumer is a bounded fragment of an
already composed labelled path, including a clipped first/last word at an output
partition boundary. This is output clipping, not inference of a permutation row
from a byte offset, first-return discovery, or a new decoder implementation.

Contract: immutable, topologically ordered binary concatenation DAG created by
`Words.intern(bytes)` and `Words.concat`; nonempty concatenations have two
nonempty children. Stored lengths are exact. A view `(word, lo, hi, backwards)`
denotes the half-open byte interval `[lo, hi)` of the original word, then optional
reversal. Empty words/ranges are legal. A subview uses coordinates in its visible
output. Invalid IDs/ranges are rejected. The trusted arena invariant is explicit;
arbitrary mutations of the public node/length lists are outside this API.

Before implementation/data, freeze these falsifiers:

1. Every view/subview must match independent dense byte slicing and reversal;
   no leaf bytes or DAG nodes may be added by creating or consuming views.
2. A length-pruned stack walker should visit at most `4*h + 2*z + 1` node
   occurrences for a nonempty z-byte request on depth h, with stack at most
   `h+1`; an empty request visits zero nodes. The bound counts repeated DAG
   occurrences, not just distinct IDs, and assumes the normalized binary DAG
   contract above. Retain a counterexample if it fails; do not silently weaken.
3. All permutations through n=4, all labels in `{empty, a, bc}`, powers 0..4,
   every start and every byte interval (both directions) must match ordinary
   walking. Include fixed points, multiple cycles and empty-labelled cycles.
4. At least 500 seeded random DAG cases with empty/multibyte leaves, repeated
   subtrees and unbalanced shapes; compare ranges and nested subviews. Add a
   depth-4096 doubling word (exponential logical output) and a depth-4096 skew
   word, requesting at most 17 bytes at distant offsets without dense expansion.
   The huge doubling case is a Python integer capability test, not a u64 layout.
5. Check invalid IDs/ranges, a single large leaf, empty ranges, and reversal
   coordinate transport explicitly. No timing claim, corpus fit, hardware run,
   compressed-transcript claim, catalogue change or production adoption.

Budget: one session; at most 600 seconds and 512 MiB for the checker, excluding
integration checks. Record code/source pins, seed, counts and raw JSON. Report
packed field accounting separately from actual Python storage; charge retained
arena, directory, length metadata and traversal stack. Preserve all failures and
repairs in an append-only investigation log. A useful exact operation or scoped
counterexample completes this bounded contribution; decoder valuation is separate.
