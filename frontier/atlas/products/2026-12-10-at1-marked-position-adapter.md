# AT-1: marked positions determine chain tuples, with a paid order adapter

Claim: `permutation-product-discovery--at1-marked-position-adapter`.

**Result:** positions of all run heads and the selected predecessor rows suffice
for every AT-1 output. Unordered position answers need sorting and predecessor
queries; an ordered marked-orbit stream permits a linear adapter. Neither
interface makes position acquisition free or avoids the short heads. The
reference implementation passes the requested small primitive-word census.

This is a functional reduction and a reference comparator, **not** an O(r)
construction theorem, a lower bound, an Open adoption, or a throughput result.

## Exact contract and proof

The input is a primitive cyclic BWT on n rows, maximal ordered run records,
primary row x0, and a supplied S of nonzero run heads. Let H include every run
start, including row 0. Define p(x) by psi^p(x)(x0)=x, with 0<=p(x)<n. A chain
starts at h in H and ends at the *positive* first return to H. Do not silently
add x0 to H: it is a position mark, and adding it as a cut changes the chain.

Ask the marked-position primitive for

    M = H union {b-1 : b in S} union {x0}.

There are at most r+|S|+1 <= 2r marks. Sort H by p. For b in S, let N be b's
cyclic successor in that sorted order. Let h be the circular predecessor of
p(b-1) among head positions, including equality. Then

    length(b) = (p(N)-p(b)) mod n, with zero replaced by n;
    source_offset(b) = (p(b-1)-p(h)) mod n;
    SA[b] = p(b).

These are the requested tuple (length,N,h,source_offset,SA[b]). The first
formula holds because p increments by one along psi and no intervening head
exists. The predecessor definition puts b-1 in the half-open cyclic chain
from h to its next head; hence 0<=source_offset<length(h). In particular,

    SA[b-1] = (SA[h]+source_offset) mod n.

The modulo is necessary. For T=`101`, H={0,2}, primary=1, b=2, the tuple is
(2,0,2,1,2): SA[h]+j=2+1=3 while SA[b-1]=0. A physical copy must additionally
clip/split at the primary seam and obey its source policy.

The unordered adapter costs O(r log r + |S| log r) comparisons and O(r+|S|)
working words after acquisition. If the primitive returns M in cyclic orbit
order, scan that stream twice: collect the ordered heads, then assign each
requested source row to the most recently seen head, starting with the last
head to handle wrap. This takes O(r+|S|) expected hash-table operations in the
supplied Python implementation (or linear work with an appropriately supplied
marked-row membership interface), plus r successor records. It is not a claim
that arbitrary dictionary lookup is worst-case constant time.

The existing marked grammar can supply that order by traversing only nodes
with nonempty mark sets and skipping unmarked children. Each leaf mark occurs
once. Charge that traversal: it is not one free "next-head query" per selected
head. The implementation separately counts independent root-to-mark descents
and the alternative ordered traversal; they are alternative readers, not two
costs to add to one candidate.

A generic marked-position primitive with construction cost C(r,|M|,n) therefore
gives this tuple operation in C plus the adapter cost. The repository's
`1612-chatgpt.md` / `1636-chatgpt.md` cite a logarithmic marked-orbit bound;
this receipt does not independently certify that literature implementation or
assign its bound to this Python reference, whose list scans, grammar and
arbitrary-width mark bitsets have additional costs.

## Why positions are not next-head answers

The exhaustive checker found two valid inputs with the same n=4,
H={0,1,2,3}, primary=1, selected b=2, p(b)=2 and p(b-1)=0:

| text (a<b<c) | run records | (length,N,h,j,SA[b]) |
|---|---|---|
| `acca` | (c,1),(a,1),(c,1),(a,1) | (1,0,1,0,2) |
| `babc` | (b,1),(c,1),(a,1),(b,1) | (1,3,1,0,2) |

The two queried positions do not determine N. The run records differ, so this
is **not** an indistinguishability proof for the full input or a pointer-model
lower bound. It identifies the information missing from a position-only
oracle response; a different algorithm may process the run records to find N.

## Chain span is not a certified copy length

For each of the first length-1 transitions, the destination remains inside an
L run. Inverting LF therefore preserves the adjacent pair and its equal first
letter. This proves a forward match of at least length-1 bytes. The terminal
transition may expose unequal first letters. The full span is not guaranteed
to match, and the true match can also extend beyond that minimum.

For `abcabcxabcabcy`, the input is

    (y,1),(x,1),(c,2),(a,4),(b,4),(c,2), primary=0, S={1}.

The answer is (7,0,0,0,7). The source is position 0, but true LCE is 6:
`abcabcy` and `abcabcx` differ at their last byte. The seven psi steps are a
chain-end span, not a seven-byte exact copy.

Preserve original labelled cuts, too. For `abcd`, the adjacency-only loop in
the pinned `long_copy_candidates/trace.py` follows row 1 for three steps;
every row is a run head, so the labelled H-chain has length 1 and true LCE 0.
Numerical adjacency cannot replace the original run-head test. This agrees
with the earlier labelled-cut caveat in `0029-chatgpt.md`; it is a regression
fixture, not a claim of discovering that caveat for the first time.

## Paid reference comparison

The comparator imports the existing `rauzy_sample_check.py` at source SHA256
`460ca64a43dc13088f9e95b98a2a0bb09d41f509577cce05d896360e92e64746` and checks
that digest before execution. It uses its psi bands and batched induction,
with the scalar length monoid instead of RLE1 state actions. Mark insertion
splits bands into singletons; r original bands become d<=r+2|M| initial bands.
It does not replace the induction with a suffix-array oracle.

For the 14-byte example, threshold 4 labels five heads as short:

| paid stage/event | exact count |
|---|---:|
| input run records | 6 |
| marked rows / head marks / short-head marks | 6 / 6 / 5 |
| initial split bands | 11 |
| strict phases / ties / full loser rotations | 2 / 10 / 0 |
| grammar joins / joins carrying a short-head mark | 13 / 7 |
| independent locate descent edges / short-head edges | 22 / 19 |
| alternative ordered marked-node visits / marked leaves | 15 / 6 |
| unordered adapter: head scan / sort comparisons / source predecessor comparisons | 6 / 11 / 3 |
| ordered adapter: mark scan visits / successor records | 12 / 6 |
| scalar selected-chain steps | 7 |
| scalar complete orbit / all-chain steps / short-chain steps | 14 / 14 / 7 |

The grammar-join count includes joins made while forming powers. A phase is
not an elementary step; list searches, shifts, sorting, bitset operations and
allocation are not counted as zero or disguised as a phase count. Construction
retains initial-band plus join nodes, each with length, mark bitmap, scalar
action, links and delta; this reference is neither O(r)-space nor a measured
machine-byte representation. Integer bitsets can use |M| bits per node. The
wrapper also materializes n psi entries and walks n rows for independent
validation; these costs are reported separately. The short-head classification
and true LCE are oracle-only diagnostics and cannot steer acquisition.

This adapter always acquires all H. It therefore offers no selectivity theorem
of o(sum selected lengths+r), even when S is small. If S is specified by a
length threshold, discovering S is another charged operation; the exhaustive
threshold fixtures use known oracle lengths solely to test supplied subsets.

The pinned note's full psi-induction 1.68r and Open strip 0.18r figures describe
other operations and workloads. They cannot be compared as equal-output timings
to the event columns above. Direct gap contraction and Open-to-H refinement
remain the separate owners' investigations; no Wikidata or T95 work was run.

## Reproduction and exact result

From repository root:

    python3 research/permutation-product-probes/at1-marked-position-adapter/check.py
    python3 research/permutation-product-probes/at1-marked-position-adapter/check.py --input research/permutation-product-probes/at1-marked-position-adapter/trace-input.json
    python3 research/permutation-product-probes/at1-marked-position-adapter/check.py --exhaustive --output /tmp/at1-marked-results.json
    python3 research/permutation-product-probes/at1-marked-position-adapter/check_contract.py

`results.json` records per-length counts for **61,837 primitive words** (binary
n<=14, ternary n<=9), **319,944** nonzero-head tuples, **319,944** singleton
restrictions and **247,348** threshold-subset checks; zero failures. Of the
head spans, **88,268** exceed the true circular LCE. The two interfaces agree
throughout. Aggregate accounting: 381,781 original runs; 635,793 initial split
bands; 23,288 strict phases; 573,956 ties; 607,377 grammar joins; 2,341,815
independent descent edges versus 1,122,165 ordered marked-node visits.
346,065 head marks are short at threshold 4; 511,618 joins carry such a mark.
The scalar all-chain sum is 672,339.

The corpus also records 11 Fibonacci words (n=2..233, r=2) and 8 binary de
Bruijn words (orders 2..9). It does not invent a definition for T_{k,L}, which
is named but not defined in the pinned AT-1 specification; this narrow adapter
receipt is not the entire family's contraction study. `contract-results.json`
records six rejected malformed/periodic inputs, 39 selected minimal-mark
acquisitions, and the `abcd` counterexample. `results-v1.json` preserves the
first reader's results; deleting the added ordered-reader fields from the final
result reproduces it exactly.

Source/task pin: `7ac0be045a254e1d841058fc85403c3c0526ded6` placement note;
implementation baseline: `25fc9cc836bc161f1e0b6cbdb12d12374c721138`.
Code, frozen criteria and raw results are under
`research/permutation-product-probes/at1-marked-position-adapter/`.
The usable result is the exact adapter and its two interface contracts. A
future faster constructor can call either adapter and compare equal tuples;
the remaining construction cost and physical-copy clipping are explicit.
