# Open's return graph is not the run-head return graph

**AT-1 result: direct substitution is false.** Existing Open edges stop at the
next retained thin-run row, not at the next Φ-chain head. They can both stop too
early and skip required heads. Refining Open's retained set gives an exact
conditional adapter, but the reported thick-strip elimination count alone does
not price this refinement, source-row acquisition, or graph traversal.

The checker takes maximal run records, primary row and selected nonzero run
heads. It prints `(length, next_head, source_head, source_offset, sa)` plus actual
cyclic common-prefix length. All 61,837 primitive binary words of length 1–14 and
ternary words of length 1–9 pass at limits 0, 1, 2, 4 and 16. These are structural
counts, not elapsed times or an i9 performance claim.

## Contract and source audit

Use a primitive cyclic BWT, `psi = LF^-1`, and H = `{0}` union maximal L-run starts.
H includes synthetic row zero; the selected set S is a subset of H excluding zero.
A chain starts at h and stops immediately before the next H member in psi order.
The primary row need not belong to H. Source-row membership is circular:
`SA[b-1] = (SA[h] + j) mod n`. Plain addition is wrong across the primary seam.
For example `101`, b=2 gives `(length,N,h,j,SA)=(2,0,2,1,2)`, source SA=0.

At source pin `25fc9cc836bc161f1e0b6cbdb12d12374c721138`, `src/open.rs` documents
whole LF-strip elimination and first return to retained rows. Its `split` and
`Pass::take` retain every row of maximal runs of width at most LIMIT and retain
the primary singleton within a thick run. Thus the exact retained set is

`R = {primary} union {rows in L-runs of width <= LIMIT}`.

The checker models the exact psi-oriented first-return product on R. It does
**not** reimplement the endpoint elimination or infer its step count. First-return
semantics are invariant under the implementation's band splitting, dictionary
sharing and wiring details. An original-coordinate row map and edge lengths are
assumed available for the adapter; acquiring these from actual retained-rank
arrays, codes and dictionary DAGs is an additional unpriced implementation cost.

Closest prior proof: the auxiliary-landmark composition in
`docs/journal/2026-12-01-independent-trigram-return-construction.md`, especially
its distinction between product anchors and scheduling landmarks. This result
instantiates that distinction for AT-1 and audits the actual Open selector.
The prior post-Open whole-row contraction STOP is not reopened.

## Counterexample required by the placement note

For `abcabcxabcabcy`, n=14, r=6, primary=0,
H=`{0,1,2,4,8,12}`. The selected head 1 follows
`[1,5,9,3,7,11,13]`, then reaches head 0. Its tuple is `(7,0,0,0,7)`.
Its destination spells `abcabcy`; its source at position 0 spells `abcabcx`.
**The seven-step span copies only six bytes.** Chain geometry must not certify
that the final byte is a valid copy.

At LIMIT=1, R=`{0,1}`. The complete existing return graph is just
`0 --7--> 1 --7--> 0`. Four required heads, 4, 8, 2 and 12, occur inside the first
edge. Three queried source rows are also eliminated. Retained endpoints and
lengths alone cannot be treated as the requested next-head outputs. The original
run records still determine the answer; this is no information-theoretic
impossibility result for algorithms allowed to inspect those records again.

At LIMIT=16, all 14 rows are retained. Every existing edge has length one, so the
edge from head 1 stops at row 5 instead of next head 0. Merely making H a subset
of R does not make a next-retained query a next-head query: composition is needed.
The separate head at row 2 has length 3 and next head 12, and also fails direct
edge substitution at LIMIT=16.

## Exact refined adapter and proof

Let Q=`{b-1 : b in S}` and refine to `R'=R union H union Q`. The primary is
already in R. Suppose a constructor supplies exact weighted first-return edges
on R', with original row identities. A single traversal of that graph suffices:

1. Begin at any H member, record provisional position zero and current head.
2. At each R' node record its current head and offset. Add its edge weight to
   provisional position and offset. If its successor belongs to H, finish the
   current chain with that accumulated length and successor; reset at the head.
3. Record the primary's provisional position. After the cycle closes at weight n,
   subtract the primary position modulo n from the recorded positions.
4. Look up b and b-1 for each selected head to emit the requested tuple.

Every edge's interior excludes R', hence excludes H and Q. Therefore no head or
queried source row can be skipped. A reset occurs exactly at each chain boundary;
induction on edges gives the exact head and offset of every Q row. Positive edge
weights partition the primitive cycle and sum to n, so provisional positions
translate to SA after one modular subtraction per record. This proves all five
outputs. It does not identify byte matches with chain spans.

The implementation initially used two dependent traversals; sharing their
prefix sums reduced this to one. `results-two-pass.json` preserves the first
attempt's exact counts. Its structural results equal `results.json`; only the
separated traversal counters change. No new constructor was introduced.

## Cost ledger and exact counts

The reference preprocessing expands psi using n assignments from r run records.
Independent verification walks psi n times and sorts rotations of the reconstructed
text (quadratic byte materialisation; deliberately a small-input oracle). Each
scalar construction of the H-, R-, and R'-return graph takes exactly n psi steps;
these are **separate** operations. None is Open's endpoint-contraction count.

Given the refined graph, the final adapter pays m'=|R'| dependent edge visits,
m' ordinary position-translation records, r completed chain records, and |S|
output lookups. It uses O(m'+r) auxiliary records. The Python reference additionally
holds O(n) geometry and quadratic rotation keys; it is not a compressed constructor.
Mapping retained ranks to original rows, computing dictionary lengths and actual
refined endpoint elimination remain unpriced.

For fixed LIMIT=t, m' <= (t+2)r+1, because thin rows contribute at most tr, H at
most r, Q at most r-1, and primary at most one. This is only an O(r) **consumer**
bound given the refined output; it is not the requested O(r) contraction theorem.
The existing Open cost 0.18r in the placement note is for a different retained
set and product and cannot be substituted into this ledger.

Summed over every primitive input in each range (threshold for short chains: <4):

| alphabet/range | LIMIT | total r | original m | refined m' | hidden H | hidden Q | short-chain edges in refined pass |
|---|---:|---:|---:|---:|---:|---:|---:|
| binary 1–14 (32,476 words) | 1 | 215,658 | 134,088 | 315,291 | 97,460 | 83,743 | 237,191 |
| binary 1–14 | 16 | 215,658 | 422,556 | 422,556 | 0 | 0 | 276,796 |
| ternary 1–9 (29,361 words) | 1 | 166,123 | 125,989 | 217,112 | 49,952 | 41,171 | 196,886 |
| ternary 1–9 | 16 | 166,123 | 249,783 | 249,783 | 0 | 0 | 214,877 |

All five limits and all counters are in `results.json`. A position query is not a
next-head query: the latter additionally requires a predecessor/successor relation
on the H positions, or the graph traversal above. This adapter resolves short
chains even when S is small; it does not prove selectivity. Its recorded
`short_chain_membership_edges` explicitly charges those touches.

On the requested trace, LIMIT=1 needs 9 refined visits, five on short chains,
versus 14 scalar psi steps for all chains. LIMIT=16 needs 14 refined visits,
seven on short chains. For `a^16 b`, r=2 and LIMIT=16 retains all 17 rows, requiring
17 adapter visits (8.5r) before constructor costs. For `a^128 b`, it retains only
the primary; refinement needs two nodes but the missing run head must be acquired.
For `(abc)^128 x (abc)^128 y`, n=770, r=6: LIMIT=16 retains four rows, hides three
heads and three sources, and the refined graph has ten nodes. These show the
threshold trade-off, not a universal lower bound.

## Reproduction and disposition

From the repository root:

```sh
python3 research/permutation-product-probes/open-head-refinement/check.py --limit 1
python3 research/permutation-product-probes/open-head-refinement/check.py --census > /tmp/open-head-results.json
cmp /tmp/open-head-results.json research/permutation-product-probes/open-head-refinement/results.json
```

For run input, `--input file.json --limit 16` reads
`{"runs":[["y",1],["x",1],["c",2],["a",4],["b",4],["c",2]],"primary":0,"selected":[1]}`.
Empty or nonpositive runs, nonmaximal adjacent runs, invalid primary, and short
primary orbits are rejected. The declared proof scope is primitive cyclic BWTs;
this is not a decoder for malformed or multicycle columns.

Additional validation: 2,088 empty/single/all-selected binary tests through length
7 at limits 0,1,16, plus five malformed/nonprimitive rejections (`subset-results.json`).

**Disposition:** direct identification of Open output with the requested chain
map is refuted. A sufficient retained-set refinement and an exact one-pass
adapter are proved and checked. No O(r) endpoint-contraction constant or <0.8r
construction claim is established. The eligible next implementation is a marked
Open strip constructor preserving H and queried source marks, with actual
elimination, row mapping, length extraction and projection costs charged together.
It requires separate constructor ownership; no production change is proposed here.

Later source context: `2026-12-10-gap-contraction-claude.md` (09:45, now on master)
reports the separate gap-only partial exchange at 1.413r scalar steps. Its
unit-port batching lead is independent of this Open retained-set comparator.
This note does not dispute that implementation, repeat its census, or claim a
better constructor. `verify.py` reproduces the subset guard result;
`check.py --census --two-pass` reproduces the preserved initial cost ledger.
