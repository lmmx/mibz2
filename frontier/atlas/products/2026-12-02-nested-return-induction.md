# Nested first-return maps without revisiting base rows

**Operation:** `nested-return-induction`. **Disposition:** exact interval reference
and structural proof, with finite falsification checks. This fills the nested
anchor connection between [sparse labelled coordinates](2026-12-01-sparse-labelled-coordinates.md)
and [first-return bands](2026-11-30-labelled-return-bands.md). Inducing a permutation
on nested subsets is classical; the contribution here is its explicit sparse-band,
word-DAG and step-count contract and a reproducible construction-cost obstruction.
There is no decoder speedup, consumer timing or production qualification claim.

## Contract and transitivity

Let p be a finite permutation with finite byte words attached to source rows.
Let nonempty B be a subset of A. R_A maps each x in A to its first **positive**
return to A, emits the concatenated source words along that arc, and records the
number of original p steps. Cycles missing A have no record. Input R_A bands
use original coordinates, and each has one translation, one exact word ID and
one positive step count. The input must already certify these words and counts
against p; validation of its interval bijection alone cannot establish that fact.

Starting at x in B, the R_A orbit lists precisely the successive A encounters of
the p orbit. Since B is a subset of A, the first subsequent B encounter is the
same encounter in both sequences. Concatenating the intervening R_A words in
order therefore gives the direct p-to-B word, and summing their step counts
gives its original length in p steps. Thus R_B(R_A) = R_B(p), including fixed
points, periodic words and arbitrary multiple cycles. Every cycle meeting B
keeps its original cyclic order restricted to B; cycles missing B disappear.
Induction is associative along a chain C subset B subset A by this same argument.

Word byte length and base-step count are different data. Empty or multibyte source
words make it incorrect to use byte length as a traversal budget. A single
empty-word fixed point still has one positive step. The reference carries both
implicitly (word DAG) and explicitly (integer step count). A marked row in B
has unchanged return semantics. A marked row outside B still requires a separately
charged entry adapter or fallback; this operation does not invent one.

## Interval construction and its boundary bound

The constructor starts one active interval for each component of B. Its state
is an original source interval, accumulated translation, concatenation DAG root,
base-step sum and number of R_A hops. It intersects the current image with R_A
source bands, translates each piece, and cuts that image at B membership
boundaries. Pieces landing in B are finished. The others continue. It performs
no base-row query, dense rank/select conversion or base permutation materialisation.
The dense arrays used by the finite checker are outside this constructor.

Let a and b be the numbers of maximal original-coordinate components of A and B,
r the input band count, and e the number of adjacent pairs inside A on which B
membership changes. Before semantic coalescing, the result has K bands satisfying

    K <= min(|B|, b + (r - a) + e).

To prove this, consider adjacent initial B rows. They remain adjacent with the
same accumulated translation, word expression and count until either their
current rows straddle an input-band boundary or their next images straddle a B
membership boundary. There are r-a boundaries of the first kind internal to A,
and e of the second. Charge a source split to its first such boundary. The unique
inverse of R_A recovers the starting pair: after departure and before that first
split both rows were outside B; the first backwards pair in B is the original
pair. Two distinct source splits therefore cannot consume the same boundary of
the same kind. Add the b initial component starts. Gaps of A cannot silently
break adjacency: a contiguous band image lies in a single A component, while a
jump across a gap is already an input-band break. Each interval split in the
reference has one of these charges. It does not merge semantically equal words
with different DAG parenthesizations, and the bound does not require doing so.

This is the earlier first-obstruction charging argument applied to the certified
induced map, including sparse gaps and the step-count labels. It bounds output
records, **not** return depth, constructor time or word storage.

## Honest cost and an explicit obstruction

Write H for the maximum number of R_A hops before hitting B and Q for the total
interval/band propagation steps. Every trajectory returns in at most |A| hops;
a charging to final pieces gives Q <= H K. Source/image validation and sorting
cost O(r log r); the reference uses binary searches for band and B boundaries,
and sorts K final records. Its total record work is bounded by
O(r log r + (Q+K) log(r+b+1) + K log(K+1)), with expected hash-interning costs.
This is not an output-sensitive O(r+K) constructor guarantee.

The active and finished interval metadata is O(K), but the append-only DAG keeps
up to Q new concatenation nodes, in addition to input nodes, all literal payload
bytes and interning-table capacity. Actual emission costs the full expanded word
length. For coordinates/IDs below 2^32 and counts below 2^64, one proposed packed
band needs 28 bytes (two u32 endpoints, i64 displacement, u32 word ID, u64 count).
Each component needs two u32 endpoints; a concat node needs two u32 children
plus any length/tag metadata. These are field counts, not measured allocations.
Input/output tables coexist during construction; Python object overhead is extra.

For p(x)=x+1 mod m on A=[0,m), equal one-byte labels, and B={0}, there are exactly
two input bands and one output band. The reference nevertheless performs m
propagation steps and retains m-1 new DAG nodes. Frozen cases m=16,64,256,1024
attain those counts exactly. Thus even constant input/output band counts do not
bound **this constructor's** work independently of return depth. The literal
payload is one byte, not a hidden output transcript, but a linear concatenation
chain still pays linear metadata. This is not a lower bound for every constructor:
arithmetic translation skipping and repetition DAG nodes could escape this family.
Their costs and behaviour at changing bands would need a distinct implementation.

## Reproducible evidence and next use

Registration was committed before execution at
`d62466988f275ff4f2e3461c83d4f190075f87dd`; code and evidence are pinned at
`cc8c07601836466c27d061b58dcfa5c3e103d0a2`. Both source receipts were read at
`cb6fc017f0441e3878387bc6c75c908c36661396`.
Run `python3 research/permutation-product-probes/nested-return-induction/check.py`.
Its [raw JSON](../../../research/permutation-product-probes/nested-return-induction/data/finite.json)
SHA-256 is `b1191a918994234ad0642bd40e38bad6f36ca3a4c589c0c1121d8dd90717f0b6`.

- 51,234 exhaustive cases: every finite permutation and nonempty nested subset
  through n=5; every binary source labelling through n=4, constant labels at n=5.
- 1,000 seeded sparse-coordinate cases through n=128, including empty/multibyte
  words, matched direct destinations, ordered words, counts and induced cycles.
- The frozen band bound passed all cases; equality occurred in 16,666 cases.
- All 12 invalid interval, cover, image, word and count fixtures were rejected.
- Four rotation cases matched the exact linear-work/linear-DAG obstruction.
- Zero failures; 3.128 CPU seconds and 10,752 KiB maximum RSS in the recorded run.
  These are budget observations, not comparative hardware performance.

The operation can serve as an exact reference when a constructor or decoder
composition chooses a second subset of already retained anchors. It allows that
work to validate words, cycle order and base-step budgets without re-expanding the
base map. The next useful implementation question is a return-aware fast-forward
primitive that skips a long homogeneous translation interval while retaining
compact repeated words. No corpus paid break-even or current Atlas price has
been established, and the programme remains open for distinct investigations.
