# What a completeness proof has to compose

The baseline is b1ae85b5. Paths below omit `research/lean-bwt/LeanBwt/` or
`src/`. See [Interfaces.lean](Interfaces.lean) for the additional checked laws
and [SettlementBridge.lean](SettlementBridge.lean). See [CHECKPOINTS.md](CHECKPOINTS.md) for independent work after that baseline.

[declarations.tsv](declarations.tsv) maps 209 fully qualified Lean names to
nodes and source locations. The replay verifies the lines, resolves
each declaration and checks its transitive axiom
dependencies. A row is evidence for the scoped claim below, never a blanket
discharge of the node. [published.tsv](published.tsv) does the same for
183 more declarations in the six reference families and the independent
interface checks. Paths beginning with LeanBwt/ there use the corresponding
[pinned source tree](CHECKPOINTS.md#published-reference-modules).
Bare filenames refer to this directory.

## Target

Fix a policy P for the whole finite byte slice. Define a deterministic reference
result on **every** slice, with bounded arithmetic, first error and absolute
cursor. On success it has consumed the complete sequence of streams and returns
the concatenation of expanded blocks in stream order. An empty stream has no
blocks and a zero combined checksum. Membership in the cyclic encoder image is
not a parsing condition. At each block use the exact n-step walk below, even if
the permutation has several cycles. Check expanded block CRCs and each footer.
The mibz2 policy rejects randomisation and trailing garbage. Specify padding,
selector excess, truncation precedence and error location too.

Prove termination, success iff reference success, byte and length equality on
success, and the specified error on failure, separately for decode and
decode_parallel with admissible thread counts and sufficient resources. For
streaming consumers qualify this by the already observable prefix, including
late failure. A range or scanner API has a different postcondition. Separately
prove agreement with the defined libbzip2 domain and encoder round trip for
supported streams. A successful checksum comparison alone implies neither.

## Dependency graph

The figure follows one route through the baseline, the six snapshots
and this audit. Blue boxes are starting interfaces. Green boxes show
specific checked results, with comparison paths dashed. The two lower
side boxes name outstanding prerequisites for the shipped guarantee.
The colour applies to the named result only. For example the OTHER
comparison covers Plain and the backward walk, leaving other engines open.

[![From reference headers through Open and private placement to the two outstanding proof obligations](dependencies.svg)](dependencies.svg)

[Graphviz source](dependencies.dot) ·
[Detailed evidence for the later snapshots](#evidence-added-after-the-baseline)

Regenerate in this directory with
`dot -Tsvg dependencies.dot -o dependencies.svg`.

### Full theorem dependencies

Each line gives one theorem schema. The inputs at right are needed together.
The four numeric columns count distinct cited declarations in the two ledgers.
**Core** is the pinned LeanBwt library. **Older** is decoder-algebra.
**Six** covers the published reference branches. **Audit** covers new
interface theorems and counterexamples here. Each citation is filed once,
even when several nodes use it. Counts show where to look for evidence,
without measuring progress. For example the two WHOLE entries establish a separation.

**M** marks a missing mathematical implication or specification, including
claims that need repair. **R** marks missing implementation refinement.
A dash closes only the mathematical statement under its displayed premises.
These are gaps local to each row. Unresolved prerequisites propagate through
the arrows. The short file names below are locators, not Lean namespaces.

```text
Node       Core Older Six Audit  Gap   Prerequisites
BITS          0     0   0     1  M/R   <- finite input, policy P
FRAME         0     0   0     6  M/R   <- BITS
HUFF          1     0  12    18  M/R   <- FRAME, BITS   stage 1
COLUMN        2     0   1     5  M/R   <- HUFF   stage 2
LF            3     0   0     1  –     <- arbitrary L, n, o : Fin n
BASE          6     0   0     0  –     <- LF
STEP         13     0   0     0  –     <- well-formed IET
PREFIX        6     0   0     3  –     <- BASE, STEP, represented surviving origin or orbit hit
FULL          4     0   0     0  –     <- BASE, STEP, tracked origin until closure
IMAGE         4     0   1    16  –     <- FULL, stable LF order, sorted rotations
SPLIT         1     5   2     8  R     <- COLUMN, LF   stage 3
QUEUE         2     0   0     6  R     <- SPLIT
ARENA         3     0   0    35  R     <- SPLIT, LF
WEIGHTED      0     0   0     1  –     <- STEP
CUT           2     0   1     7  –     <- ARENA (both boundaries), STEP   stage 4
BANDS         1     2   0     1  R     <- ARENA, CUT, WEIGHTED
MIRROR        0     0   0     8  R     <- ARENA, CUT, WEIGHTED, BANDS   Anneal side edge
WIRE          5     2   0    10  R     <- BANDS, QUEUE   stage 5
RANKWALK      0     0   0     7  –     <- wire and word equations on retained rows
CHASE         7     3   1     4  M/R   <- WIRE, RANKWALK, retained mark   stage 6
OPEN          4     3   3     0  M/R   <- CHASE, dictionary realization, byte limit   stage 7
OTHER         0     0   7     0  M/R   <- COLUMN, LF, FULL
INVERSE       0     7   4     3  M/R   <- OPEN, OTHER, route selection and clean retry
RLE           7     3  10     4  R     <- INVERSE   stage 8
BLOCK         2     4   6    17  R     <- RLE, CRC convention, FRAME
CHAIN         0     2   2     9  M/R   <- FRAME, HUFF, BLOCK, P
SPEC          0     0   8    12  M/R   <- CHAIN, candidate plans
PLACE         0     0   2    12  M/R   <- SPEC, BLOCK, exact sizes
SERIAL        0     0   0     0  R     <- CHAIN, INVERSE, parser and error refinement
PARALLEL      0     0   4     4  M/R   <- SPEC, PLACE, ordered streaming route, clean retry
WHOLE         0     0   0     2  M/R   <- SERIAL, PARALLEL, totality and error priority
ROUNDTRIP     0     0   2     1  M     <- WHOLE, IMAGE, inverse front-end and RLE encoder laws

SCAN          0     0   0     0  M/R   <- FRAME, HUFF, stored checksum fold
RANGE         0     0   1     9  M/R   <- FRAME, HUFF, BLOCK, supplied level and bit range
READER        0     0   5     6  M/R   <- CHAIN, ordered outcomes, source and read semantics
```

The final three rows describe additional public observations. A proof of WHOLE
alone would leave these unresolved. FULL provides the functional oracle.
PREFIX gives an independently verified alternative for applicable routes.
MIRROR is a side result. It connects the mathematical trial loop to the
same destinations and words. Using the Rust trial postcondition still
requires its full entry relation and successful return.

### Counterexamples that change the statement

These failures occur in mathematical interfaces. Proving the Rust
representation faithful could not make the original implications true.
The final column gives a usable replacement or states what to specify.

| Node | Hypothesis that fails | Checked witness | Replacement |
|---|---|---|---|
| HUFF | Success implies a Kraft-valid table | [Codes.overfull](CodeCheck.lean) | Match reachable integer codes within the physical payload, [Payload.item_iff](PayloadCheck.lean). |
| IMAGE | Equal periods and symbol counts suffice | [Image.malformed](Image.lean) | Require every walk to be a rotation of the same word, [Image.all_rows](Cycles.lean). |
| CUT | Any requested width is reached | [overshoot](Interfaces.lean) | Establish both cumulative boundaries, [exactCut](Cut.lean). |
| ARENA | Equal node lists and valid exchanges determine the read | [Gaps.view and distinct](GapLabel.lean) | Preserve occurrence identity across axes, [Labelled.assembled](Ends.lean). |
| RLE | At least enough requested space ensures all fills succeed | [Backend.overrequest](BackendCheck.lean) | Require the exact sum for full calls and exhaustion, [exact_requests](BackendCheck.lean). |
| BLOCK | Equal length and CRC determine bytes | [Backend.same_checksum](CrcCheck.lean) | Prove byte equality before acceptance. Protect block order separately from the fold. |
| INVERSE | A correct fallback repairs any fast path | [wrong_success](CellsCheck.lean) | Every reported success must be sound. Keep unverified writes private on refusal. |
| SPEC | The global completeness premise is available on all valid inputs | [Real.impossible](RealCheck.lean) | Cover the successful blocks at reachable levels, [Chain.accepts](ReachCheck.lean). |
| PLACE | Passing the chain gate checks plan lengths | [Place.blind](PlanCheck.lean) | Tie the lengths to the same worker results as the bytes, [Place.placed](PlanCheck.lean). |
| WHOLE | A suitable body parser can reconcile the two whole-input error policies | [Payload.no_body](PayloadCheck.lean) | Specify the order of flag and overrun checks before entering the body. |
| RANGE | The whole result determines range behaviour | [Ranges.separation](RangeCheck.lean) | Keep the end bit and relative block index through the range check. |

## Proof obligations and evidence

**BITS, FRAME, HUFF.** Show the MSB register simulation with real bit position,
bounded lookahead, zero-fill versus actual overrun, exact EOB rewind and the
same failure order. Parse BZh1..9, markers, stored CRC, flag, 24-bit primary,
in-use masks, 2..6 groups, selectors (consume surplus), bounded length deltas
and canonical code assignment. Prove every accepted lookup, including packed
multi-symbol entries, unused tables, partial last group, group changes every
50 symbols and compact EOB, agrees with a sequential parser on symbols **and
cursor**. Decide malformed and incomplete tables against the chosen policy.
See bits.rs, block.rs read_block_header/read_selectors/read_lengths,
decode_runs_inner, huff.rs and stream.rs Scanner::next_compact.
LawAwareMath.u16LutPair_exact is field arithmetic. It does not establish which
code a bitstring denotes.

**COLUMN.** Prove selector MTF separately from byte MTF. Starting with the
ordered used alphabet, RUNA and RUNB add 1 and 2 times successive powers of
two, least significant first. Flush before a nonrun or EOB. A nonrun data code
s selects position s−1 and moves it to front. Prove nonempty bounded expansion,
final primary bound, and equivalence of compact symbols, runs (including
record splits), counts and materialised column on every accepted block.
LawAwareMath.affineMtfApply_eq_mtfMove covers one mathematical update.
Observability/FrontRigidity.mtf_list_rigid is a distinguishability result.
Neither implies runs.rs front_compact, runs/ranks.rs try_front or mtf.rs
implements that transducer.

**LF, BASE.** Let π = LF = inverse of stable sort of L and Ψ = π⁻¹. The
reference byte j is L[Ψ^(j+1)(o)] for 0 ≤ j < n. BWT.lf_lt_lf_iff,
lf_val_eq_count and lf_const_run_translate give the stable occurrence mapping.
IET.WordIET.ofColumn uses maximal equal runs, labels starting at **zero**,
and single letters. ofColumn_wellFormed, ofColumn_totalWidth, ofColumn_word_pos,
ofColumn_wordAt, ofColumn_eval_eq_lf and Elimination.ofColumn_represents
connect it to π. This construction assumes L is already available.

**STEP, PREFIX, FULL, IMAGE.** FirstReturn.firstReturn_symm_comp,
returnWord_getElem and firstReturn_subset_one/two establish positive return,
orientation and one/two-hop composition under their subset hypotheses.
Elimination.WordIET.step_eval_wordAt, step_wellFormed, step_totalWidth and
step_represents justify right-end induction. Cost.elimToWidth_spec bounds
residual width above by the target. elimToWidth_represents transports
representation and positive words. Inversion.tourReadout_eq_walk needs a
survivor p and offset r inside its word with π^r p = o. startRow_spec and
tourReadout_startRow_eq_walk obtain these given orbit intersection.
tourReadout_bwt specialises to a genuine transform. The lemmas elimToPrefix_spec,
elimToPrefix_zero_fixed and tourReadout_of_fixed support stopping on the
origin cycle even when that intersection would fail. invertBWT_eq_walk holds
for arbitrary columns. BWT.bwtLast_iterate_psi_origPtr and invertBWT_bwt
give the encoder-image theorem. Audit.any_sort removes the encoder tie-order
assumption using Tuple.unique_monotone and rotation_bwtPerm_iterate_lf.
FrontRigidity.bwt_pair_injective is not surjectivity.

### Cyclic image

For a nonempty column L let Wᵢ be its n-byte forward walk from row i.
The following three statements are equivalent for **any fixed** row o.

1. L is the last column of the cyclic transform of some text.
2. The last column obtained by transforming Wₒ is L.
3. Every Wᵢ is a cyclic rotation of Wₒ.

[Image.lean](Image.lean) proves `at_row` by re-indexing the sorted
rotations with the chosen row as origin. This proves `criterion` (1 ↔ 2)
and `one_necklace` (1 → 3). The theorem `fixes` identifies *all* LF
return times at any genuine row with the text's cyclic periods. LF
preserves the order of tied rows. A period therefore makes that iterate
increasing on the finite row order, hence the identity. In particular
LFⁿ is the identity. This does not require n distinct rotations.

[Cycles.lean](Cycles.lean) proves the converse (3 → 1). Even for a
malformed column the list of Wᵢ is lexicographically ordered. While the
initial symbols agree, stability preserves the row order at each forward
step. Under (3), W at the next row agrees with the one-place shift on the
first n−1 symbols. The common letter counts force agreement at the final
symbol too. Counting all pairs of starting row and displacement in two
orders gives equality of the multisets of walks and rotations, **with**
multiplicities. For fixed displacement each row occurs once because Ψ is
a permutation. For fixed row every rotation occurs with its usual
multiplicity by (3). Sorting forces pointwise equality, and the last
letters recover L. See `ordered`, `successor`, `of_common` and `all_rows`.

The [six-row separator](Image.lean) has Ψ = [3,5,1,4,0,2], equal
periods and the correct letter multiset in *every* walk. The two cycles
spell different rotation classes. [images.py](images.py) exhausts nⁿ
columns at each n from 1 through 5, covering every ordered alphabet by
order-preserving relabelling, then 3⁶ at six rows and all binary columns
from 6 through 10. It checks the criteria against the explicit set of
last columns. CBCABA is the unique ternary separator at width six. The
first binary ones are BBABAABAAA and BBBABBABAA at width ten. These
minimum claims are finite enumerations, independent of the Lean proof
that the six-row example separates.

### Admission and inversion

**SPLIT, QUEUE.** For maximal runs of width ≤16 keep all rows. In a wider
one keep only o if present. Neither short fragment is reclassified by length.
For domain rows S in increasing order write ρ(x) = number of earlier kept
rows. [Audit.admission](Admission.lean) proves strict order, |S| = m,
mark < m iff o < n, and S[mark] = o given o < n, for RankGaps.runs,
split and count at any limit. This uses width preservation, sublist
inclusion in the original range, and an exact filter count for the mark.
Audit.fifo then proves BigLeaps.buildFlatQ applied to those retained
runs is exactly the retained bytes of the input column zipped with ranks
starting at zero. Stable filtering therefore yields, for each byte a,
exactly [ρ(x) for x in S with L[x]=a] in increasing order.

[Audit.Slots](Slots.lean) constructs the increasing enumeration from
Fin m onto the actual retained set. Its inverse is ρ. Write C[r] for
the letter at domain rank r. The image slot σ(x) = LF_C(ρ(x)) is a
bijection and σ(x) < σ(y) iff LF_L(x) < LF_L(y). By `position`,
σ(x) is exactly the number of smaller-byte tokens plus the number of
earlier same-byte tokens. `fifo_at` retrieves ρ(x) at that within-byte
ordinal. `drain` therefore proves that the existing `queueWireByte`
yields (dst(σ(x)), ρ(x)) for any global destination function dst.
This discharges the logical FIFO interface. Prove that
the physical queues implement this order, with the correct
counts, cursors, spill/chunk order, snapshot cuts, crossing convention and
absence of logical loss at capacity, or clean refusal. RankGaps.scatter_rank
establishes the stable thin offset for a supplied piece list.
LawAwareMath.prefixPass1_eq_serialPass1 has no primary argument.
BigLeaps.directBandScatter_exact_per_byte takes bandDst as input.
TicketWire.wire_of_counters and packed_fields handle conditional clip and
field identities. Audit.epoch proves recovery given exact per-byte cuts.
See open.rs split/take_marked, runs/ranks.rs emit and queue, open/outq.rs.
Prove the actual admission predicates imply these invariants for every version.

**ARENA, CUT, WEIGHTED.** Distinguish retained ranks from original rows.
Let Q[k] be the domain rank at stable image position k among the retained
rows. Put m extra positions before the n original coordinates. The required
initial exchange and edge labels are

```text
k < m                    → m + π(S[Q[k]])   []
m + x, x retained        → ρ(x)              []
m + x, x not retained    → m + π(x)          [L[x]]
```

The domain order prepends image terminals and the image order prepends domain
terminals. The following results prove all three equations directly from
the split pieces, including ties and omitted zero widths.

### The labelled exchange

[PieceOrder.lean](PieceOrder.lean) proves the row-order component.
Expanding split pieces into (piece, original position) pairs gives
the original column with positions 0 through n−1. In the image, equal-byte
pieces remain in domain order. Consequently the pair at domain row x
occurs at image index LF(x) (`Audit.Pieces.whole`). After filtering both
sequences to retained pairs the corresponding indices are ρ(x) and σ(x)
(`retained_image`). Both use uniqueness of the sorted order on byte and
original position. The proof covers either side of a split primary.
RankGaps.order_eq and arena_eq compare coordinate conventions. Their
result alone cannot identify the exchange.

[Labelled.lean](Labelled.lean) numbers each terminal by its side and
position in its original node list. A strip retains its piece identity
on both axes. Prepend the **same tagged terminals in their original
order** on the opposite list. Erasure recovers both lists of
RankGaps.arena for either coordinate convention (`erase`).
`projection` expands each axis to cell resolution. Hide terminal tokens,
leaving exactly a blank at each retained cell and the strip label plus
its offset everywhere else. The filtered terminals are precisely those
blanks in order. The labelled lists have the same two prefix boundaries
(`cuts`). [LabelWF.lean](LabelWF.lean) proves positive widths, uniqueness
on both sides and permutation. The strip proof uses disjoint original
row positions. Each nonempty gap is unique even when widths repeat.

[Ends.lean](Ends.lean) uses `covered` to recover the *same label and
offset* at an original retained cell and its filtered index.
With the two index theorems this proves both terminal equations.
`uncovered` and stable image order give the strip equation.
`route` uses locate_eq_some_iff on the opposite list to derive eval.
`Audit.Labelled.assembled` therefore needs only a valid primary.

[Cut.lean](Cut.lean) proves Audit.exactCut by preserving a list boundary
of cumulative width m on both sides.
Above m, both tails then fit in the suffix. Splitting a winner replaces its
interval by two adjacent widths with the same sum on that side. On the
other side only suffix width is lost. Equal widths replace in place or close.
Audit.boundaries proves that both RankGaps.arena lists have precisely
this boundary for either coordinate convention. This holds for any supplied
piece list. Audit.Marked.batched applies the published spiral equivalence
to this labelled initial state. Audit.repeated_gap shows why an extra
labelling step is necessary. On A B^17 A at primary zero, the domain side
contains two equal Node.gap false 1 values. Taking those values as identities
fails Nodup. Rust allocates distinct node IDs.
Generic WellFormed alone is too weak. [A shorter witness](#gap-identity)
even preserves well-formedness on both sides of the comparison and
changes actual settled bytes.

Audit.weighted proves a nonempty original path for each surviving edge,
with every internal coordinate outside the **actual** residual prefix and
the edge word equal to reverse-path concatenation. It needs positive widths,
allows empty words and uses the checked step, without requiring that this
arena already represents a unit-letter permutation. For a cut exactly at m,
the displayed map follows π from x = S[Q[k]] up to its next retained y.
The terminal edges contribute no letters. [Open.lean](Open.lean) proves Audit.band for exactly these three row equations and the two boundaries. It identifies that first hit and word uniformly. Still realise sealing and band splitting
in open/endpoint.rs, including dictionary entries, long words and any batched
steps. An alternate two-step cut must separately prove its admission premises
(TwoStepSelection.twoStepLitElim_valid, RankGapIntervals.intervalCut_valid).
No independence result for arbitrary subsets follows from these lemmas.

**MIRROR.** [Mirror.lean](Mirror.lean) renumbers every active label
by its one-based position on the top list. `restore` and `row` preserve
the location, destination and associated bytes. `Labelled.census` and
`Mirror.initial` supply the pure width and index bounds for n units left
and one reserved node. `loop` applies the existing Anneal transport.
For each slot, apply `band` twice and cancel the common final letter
from both word equations. `sealed` thus identifies the entire mirror
cut with the labelled cut, pointwise on m slots. This works even for
empty terminal words. Words on the right are mapped by UInt8.ofNat.
LF is computed before this map, so use byte-valued columns for a byte
interpretation. [The rest of the entry relation](CHECKPOINTS.md#anneal)
and correspondence to a running implementation remain separate.

**BANDS, WIRE, RANKWALK.** At k seal destination ρ(y), append L[x] to
the excursion, and scatter to edge slot ρ(y) with successor Q[k]. Show every
slot is written exactly once with the right payload. WordIET.eval_flip_eval
and toPerm give inverse identities for an abstract well-formed exchange.
They cannot establish queue order or packed link contents. For any rank r,
row(next r) must first-return under π to row(r), and edge(r) must be
returnWord at row(next r). Audit.ranked proves every byte index i < k of
k such edge visits equals the forward walk. It does not require a single
cycle, injectivity of the rank representation or visitation of all ranks.
Audit.open_read derives those two equations from Audit.band and the
scatter rule, using inverse first return to exhibit the slot feeding any
given rank. It is parametric in both rank and slot bijections. There is
no remaining need to postulate first-return behaviour of the output graph.
`Audit.Slots.read` now instantiates the rank and slot bijections from
the split and derives scatter from the indexed writes of `queueWireByte`.
[Audit.Slots.pop_iff](Scatter.lean) proves the converse, so there are no
extra logical pops. For any well-formed sealed map of width m the destination
function is the composition of two permutations, stable LF on C and the
sealed map. `in_bounds` and `once` give exactly one (byte, ordinal, rank)
per destination and exclude stray writes. `realize` constructs the graph
using the inverse composite. `assembled` proves its whole marked readout.
Single assignment requires no semantic identification with the original
column. That identification is essential to the byte result.

[Marked.lean](Marked.lean) gives explicit functions for
the graph. `next` is the inverse destination permutation.
`edge` appends the retained byte to the corresponding return word.
`writes` is the indexed FIFO law for every pop and `scatter` gives the
same statement in row coordinates. `clipped` proves the first n bytes
after n visits agree with Decoder.walk. `block` uses Audit.prepared and
Audit.from_read for the same pieces at threshold 16 after successful
MTF with a distinct alphabet and a valid primary. This leaves the physical
queue, labels, dictionary and writes to be verified against the model.

**CHASE, OPEN, OTHER, INVERSE.** Show actual anchors, sentinels and lane
joins reconstruct the marked cycle alone in order, with exact handling of
short cycles, offsets, dictionary expansion and truncation after n bytes.
The definition tourReadout uses n visits. tourWords_tourLength_spec
and tourReadout_eq_take_tourLength justify the shorter budget-based
readout on the stage page. spelledLength_eq proves the resulting byte count.
Cost.tourLength_eq_totalWidth_of_singleCycle has a cycle hypothesis.
The chase page also describes refusal when its one-tour checks fail.
LawAwareMath.clusteredAnchors_concat_eq assumes the equality it returns.
spellLitPrefix_eq_spellStream covers abstract literal expansion.
See open.rs emit, open/lanes.rs and open/out_tail_tour. Separately establish
Cells, Segmented, table walks and cooperative paths against the same arbitrary
walk or prove a path unreachable for the stated entry point. See cells.rs,
bwt.rs build/walk/walk_back, parallel.rs and coop.rs. Prove each successful
route agrees, each terminal error is justified, and each refusal restores
enough original input and scratch invariants for retry, even across blocks.
See lib.rs decode_block_compact, queue_ranks, invert_queued and open.rs
SeqRouted, OpenCells::cap. No theorem needs a heuristic to choose optimally.

**RLE, BLOCK.** For each block reset RLE state, expand exactly four equal
literals followed by an unsigned count into 4+count bytes, consume that
count once, and reject a dangling quartet. Prove state carry across internal
tiles and word seams, exact output length, plan/finish equivalence and CRC on
expanded bytes. See rle.rs unrle_scalar/plan, open/interval_rle.rs, crc.rs
and lib.rs finish. CertifiedInterior.triple_iff/clean_iff assume certification.
LawAwareMath.rle1Quartet_adj_eq is local. BigLeaps.dictRLE1_clean_compose
assumes clean inputs and seam. dictCRC_homomorphic and laneSplitCRC_homomorphic
use an abstract monoid. AdditionalFacts.tail_bytes is length arithmetic.
The sibling model supplies the concrete state action (MSB-first
0x04c11db7, init and final XOR 0xffffffff) and length-aware composition. Prove agreement with the actual checks.

**CHAIN, SPEC.** Prove progress and exact coverage starting at bit zero,
each block starting at the preceding parser end, never at a mere magic hit.
Fold checked block CRCs from zero by rotate-left-one then XOR, in order.
Check end marker and footer before byte alignment, restart at the next header
with reset CRC, exhaust input. A speculative success must be a witness of
this chain with matching levels and no extra plans. A false hit, omitted
candidate, limit, bad plan or partial success must cause refusal or exact
reference failure as appropriate. Completeness may come from fallback even
if the scanner misses hits. See stream.rs, lib.rs combine/decode_blocks,
placed/contiguous.rs candidates/valid and pooled/par_fused.rs.

**PLACE, SERIAL, PARALLEL, WHOLE.** Each verified expanded block i has interval
[sum of earlier lengths, sum through i). Audit.placement proves the pointwise
list law. Audit.assign computes these starts recursively. Audit.completion
proves that any permutation of those addressed byte writes yields the
flattened block list, leaving the old suffix untouched. Thus assignment
and coverage suffice for this ideal overwrite model. In Rust show checked
additions, capacity, exact prefix assignment, single publication, complete
writes, stable retained bytes across growth and no stale tail.
Prove final acceptance only after joins, plan validation and checksums.
On direct refusal exclude unverified output from the retry. On streamed failure identify the
first observable error and prefix even if later workers finish first.
See placed/contiguous.rs State, Pool::take, Decode::epoch, budget.rs,
lib.rs decode_parallel_direct/decode_parallel_shaped, parallel.rs publish
and whole.rs. Progress needs explicit worker and resource assumptions.
A sequential reference plus these simulations implies WHOLE. ROUNDTRIP
also needs encoder-side correctness and supported policy assumptions.

**SCAN, RANGE, READER.** Prove that src/read.rs:767 returns every parsed
span with the right stream number, level, global block index, bit interval
and stored CRC. Prove the final iterator step checks structure and the fold
of those stored values. This can succeed with bad primaries or block CRCs.
A proof using only already verified blocks silently excludes those cases.

For src/lib.rs:1509 show the range check follows header and Huffman parsing
but precedes MTF, inversion and block verification. State exactly which
prefix is appended, which metadata survive success, and how relative
block numbers and error priority are calculated. A footer read stops the
range and returns its stored CRC, even when the footer ends outside the
requested range. Matching a scan to successful range calls additionally
requires exhaustive scanning, consistent levels, per-block verification,
stream segmentation and ordered assembly. For the sequential and parallel
readers, establish the maximal committed prefix, pending errors, EOF and
the effect of the caller's buffer sizes. A theorem about an already supplied
list of worker outcomes leaves their origin and publication open.
[Audit.Delivery.drain](ReaderCheck.lean) supplies a sufficient number of
positive reads for any grouping in the reference model. A schedule for
the combined prefix [can finish earlier](CHECKPOINTS.md#when-does-a-read-schedule-finish)
than for the original blocks. The pool can also surface a pending error
on a zero-capacity call.

## Evidence added after the baseline

The [backend checkpoint and independent checks](CHECKPOINTS.md#backend-published-at-1021)
add a BZh level lemma to FRAME, byte-level scalar, plan and list-buffer
equivalence to RLE and a left inverse for one RLE encoder to ROUNDTRIP.
Audit.Backend.agree connects this RLE definition to the sibling model.
Audit.Backend.exact_requests supplies the missing exact sum condition for
PLACE in the abstract chunk model. This first checkpoint has no full
grammar, schedule, physical destination or Rust refinement.

The later [reference snapshots](CHECKPOINTS.md#published-reference-modules)
change the mathematical status of several rows. Use the following
overlay in addition to the baseline ledger. The [executable join](CHECKPOINTS.md#an-executable-join-and-a-smaller-completeness-hypothesis)
takes one path through these snapshots without equating all their definitions.

| Edge | Additional checked evidence | Remaining implication |
|---|---|---|
| BITS → HUFF → COLUMN | Audit.Cursor.progress, Audit.Codes.decode_iff and tables, [Audit.Payload.item_iff and no_suffix](PayloadCheck.lean), FrontEnd.decodeBlockToBwtInput_spec, decodeRootLut1_eq_decodeSlow, packMultiEntry_eq_decodeSlowMany, decodeCoalescedRun_eq_decodeGroupsRef, symBuf_pushNonEob_toSyms | Independent header grammar, real input bounds and precedence on error, fast reader to parser and Rust. The bitmap error is a counterexample to exact agreement. |
| SPLIT → QUEUE → WIRE | Audit.records_eq, Audit.gates, Routes.withinCap_iff_exact, Audit.Marked.represented and scatter | Prove the actual storage implements those labelled pieces and scatter. The lazy predicate alone is insufficient. |
| CUT → BANDS | Settlement.spiralStep_eq_iterate_step, Audit.Batch.same and Audit.Marked.batched | Refine the actual update and stopping rule. An arbitrary target need not work. |
| BANDS → CHASE | Audit.Marked.repeated and anchored instantiate the published marked-cycle and anchor laws | Show the actual scheduler follows the required segments. |
| OPEN, OTHER → INVERSE | Routes.walkPlain_eq_refCheckedInvert, walkBack_eq_walkPlain, runOpenEmitter_sound, all_shipped_routes_eq_refCheckedInvert, CellsLanes.cooperative_eq_walk and cellsStep_commutes_wordIET | Establish VerifiedAttempt or EngineFastPaths.Sound for all actual successes. |
| COLUMN → INVERSE → RLE → BLOCK | Audit.Join.finish_eq, Audit.Items.routed, BackEnd.finishBlockInPlaceTiled_eq, crcUpdateSliced_eq_bitwise, Audit.Backend.consume and stream | Recover the right body, bounds, cursor, error payload and stored checksum. |
| CHASE → RLE → BLOCK | Settlement.scanLongWordFlags_interior_iff, countOnlyEdit_eq_unrleRef, SettleState.complete_sound and Audit.Pages.chunks | Establish guards, chunk spelling, retry reconstruction and page safety conditions. |
| CHAIN → SPEC | Parallel.blockMagicsParallel_eq_reference, walkChainAux_sound and streamFallback_eq_seqDecodePrefix instantiated by Audit.Join.oracle and recovery. Audit.Chain.accepts with a reachable-level condition. Audit.Nested.candidate and crossed separate even a verified local item from a chain position | Resolve precedence, establish the actual candidate to worker relation or retry. BackEnd.decodeStreams still takes a separate body parser. |
| HUFF → SCAN, RANGE | Parallel.decodeBlocksRange_single_span and [Audit.Ranges.consecutive](RangeCheck.lean) on matching contiguous successful items. Audit.Ranges.separation rules out inferring this API from every sequential whole-stream observation | Construct actual scanner spans and keep EOB positions through primary failure. Prove mutable prefix and range metadata. |
| CHAIN → READER | Parallel.bzreader_parallel_in_memory_eq_sequential, drainReady_any_perm_eq_seq, drainReader_to_completion_eq and Audit.Delivery.drain | Connect the underlying source, indexed outcomes and actual read schedule to the premises. |
| SPEC → PLACE → PARALLEL | Parallel.contiguousValid_sound, deferred_placement_any_order_eq_concat and runEpochs_eq_concat. [Audit.Place.direct](PlanCheck.lean) constructs plans, writes and retry for the common-reply model | Show that actual delayed finishes give the same lengths and writes. Produce the indexed outcomes and prove progress. |

The two available whole-input definitions are provably incompatible
on a 15-byte input. [Audit.Payload.no_body](PayloadCheck.lean) rules
out resolving this by providing any parser to BackEnd alone.

The new composed model has the following shorter, **checked** path.

```text
bytes → Parallel.seqDecodePrefix using Audit.Join.oracle
         ├─ BZh framing and item cursor → FrontEnd.decodeBlockToBwtInput
         ├─ successful block → Audit.Marked.inverse = Routes.walkPlain → BackEnd.finishBlock
         └─ stream fold, footer, alignment and concatenation → prefix + terminal error
pool_sound → streamFallback = that prefix and terminal error
pool_sound + Covers + sequential success → walkChain accepts those blocks
guessed positions and levels → call the oracle → pool_sound
pool_sound → compute len and offsets → permuted writes into private buffer
           → gate + capacity or discard + retry → same whole result
```

[MarkedCheck.lean](MarkedCheck.lean) lifts across byte types using
`lf_val_eq_count` and preservation of unsigned order by UInt8.toNat.
`plain` includes the invalid-primary case. `replace` proves equality of
the entire block oracles as functions, even at unreached positions and
levels. `streams` transports prefix and first-error equality under pool
soundness. The mathematical Open path can thus replace Plain without
changing the sequential definition. That definition still needs a
correctness theorem against P. The overrun
separations disprove exact error agreement as it stands. The input to
`pool_sound` is an abstract worker relation. No theorem here connects that
relation or the reader and placement transitions to all Rust executions.

The stronger [placement path](CHECKPOINTS.md#deriving-speculative-addresses-and-retry)
does not need Covers. `Place.work` calls the same oracle for each guessed
level. `Place.recover` works with *any* sound worker replies, including
missing ones. A common reply supplies both the plan and the final bytes.
This is a sufficient interface for WHOLE relative to that oracle, with
list writes. It gives no necessity or completeness result for direct
admission. In particular even a correct first reply can be discarded.

On the frontend path [PayloadCheck.lean](PayloadCheck.lean) removes
the successful Huffman lookup and grouping steps from the assumptions.
The remaining parser dependency is the raw header, including the selector
and length transducers. `item_iff` still uses the reference readBits
convention. No lookup after the returned payload cursor can justify a
successful symbol.

## A second checked path, outside the stage pages

The strongest existing model is broader than the library root. In
`research/composition-probes/decoder-algebra` the following path is real.
The graph files this contribution under Older. The `*.lean` file names
here are locators, while `Decoder` and `Decoder.Lane` are namespaces.

```text
Block(alphabet, symbols incl EOB, limit, primary, expected CRC)
  → Decoder.mtf → expand → primary check → walk → consume
  → Result → ordered list of results → verifyStream
```

* **COLUMN and SPLIT.** Decoder.lean supplies an executable MTF/run/error
  model. Laws.splitMTF proves direct split production agrees with that
  model. unpack_split preserves the expanded column. Program.prepare_eq,
  pass_eq and abstract_pass compare four producers including cap-127
  partition/recombination. This discharges an abstract transformation,
  not legal-table initialisation, symbol parsing or proof of bounded Rust
  implementations. Audit.maximal proves that a successful model MTF output with a
  duplicate-free alphabet equals RankGaps.runs of its expanded column.
  Audit.prepared then identifies every prepare result with the input to
  Audit.admission and Audit.fifo. The type itself allows any natural
  symbols and alphabet. Audit.duplicate_alphabet breaks maximality and
  changes the retained width. Audit.wide_literal separates checksum
  success from the byte type. Audit.unused_suffix and Audit.missing_end
  delimit the EOB contract. The latter differs from the Rust scalar
  helper on a synthetic input outside the parser image.
* **The bypass matters.** Program.program projects `unpack z.1` from a
  pair of pieces and arena. Replacing the second projection by any arena
  leaves that readout unchanged. Inductor requires its result equal
  `(induce xs.get t).1` by subtype. Consequently inductor_eq obtains
  equality by construction. The model rebuilds ofColumn and invokes a
  prefix route with an existential orbit test and plain walk fallback.
  Decoder.route_eq, roundtrip, decode_eq, runRoute_eq, correct and
  FlatPairs.through_crc are useful checked equalities in that model.
  They do not use the terminal arena to produce Open's links.
  FlatPairs.replay_ok and seal_view concern abstract views and tapes
  satisfying agreement, not packed production dictionaries.
* **WIRE through OPEN.** GraphView.graph_words and renumber link
  flip.eval to the graph model. Observability.orbitOutput_conj and
  orbitOutput_off_orbit justify relabelling and irrelevance of untouched
  orbits under their hypotheses. listBandMaps_mergeCoherentBands preserves
  the supplied relation. spellTape_relabel, spellTape_merge_two and
  spellTape_unused_dict are representation laws. Lane.lane_law handles
  the constructed itinerary with visits summing to k. Laws.clip,
  stream_spell and par_fused account for clipping before settlement.
  This is stronger than just list concatenation. Still show the concrete
  scheduler produced that itinerary and the seal produced those bands.
* **RLE and BLOCK.** Observability/ChaseSpelling.unrleList is a second
  executable RLE1 definition, with rle1_collision_n10_valid and
  rle1_collision_n5_unfinished. Settlement.lean defines state transfer
  and proves Lane.append, implements, consume_eq, crc_affine and shift_crc
  for actual UInt32 crcByte. Synchronize.glue_eq and stitch_eq compose
  summaries. Audit.settlement proves agreement with unrleList on all
  natural lists including malformed ends. Audit.program_spec then reduces
  every abstract producer, consumer, route and target to the same MTF,
  bounds check, stable walk, list expansion and checksum computation.
  Audit.from_read lifts pointwise agreement through clipping before
  RLE1. Given successful MTF and a valid primary, settlement of any
  spelling with that n-byte prefix equals the whole program result,
  including an unfinished quartet or failed checksum.
  Missing here are byte/field bounds from parsing, error mapping and
  implementation refinement, not the existence of RLE or CRC mathematics.
* **CHAIN.** Stream.worker_eq and stream_split compare lists of already
  supplied jobs under the *same* verifyStream. Audit.verified exposes
  the exact flatten and ordered UInt32 fold for success inputs.
  Audit.first_error proves leftmost block failure wins even over a bad
  footer. The input has no offsets, bit parser, candidate set, multi-stream
  reset or worker memory. These are genuine remaining interfaces.

Other scoped results include cell-return-trace/Cells.same_time and unique_slot
on excursions, ordered-phrase-column/Ordered.ordered_column for its own
monotone cut, prefix-group-decoder/Fusion.fused_eq_ref for a two-lookup
reader and low-thread-worker-only-adopt/Marked.chase with an explicit cycle
hypothesis. None is a simulation of all shipped alternatives. These files
were source-inspected separately from the modules rebuilt by run.sh.


## Gap identity

[Audit.Gaps.view](GapLabel.lean) shows that equality in RankGaps.arena
does not uniquely determine a semantic exchange. Use the split of B¹⁷ A
at primary 0, with limit 16. The true text A B¹⁷ has 18 distinct rotations
and is its least rotation. The retained domain ranks are 0 for B at row 0
and 1 for A at row 17. In image order the two tokens appear as A then B.
Write I for the one image terminal of width two, D₀ and D₁ for the two
domain terminals of width one, X for the remaining B strip of width 16.

| Order | Faithful labels | Changed labels |
|---|---|---|
| Top | I D₀ X D₁ | I D₀ X D₁ |
| Bottom | D₀ D₁ I X | D₁ D₀ I X |
| Sealed slot destinations | 0, 1 | 1, 0 |
| Links from domain rank 0 | 1 via A | 0 via B¹⁷ |
| Links from domain rank 1 | 0 via B¹⁷ | 1 via A |

Both label assignments erase to the **same pair of Node lists**.
The same function from Nodes supplies widths and initial words.
`wf` and `cuts` establish both structural checks. `exit` isolates the
wrong exit at position 2, even though every row in the strip translates
correctly. `halt` relates 18 ordinary steps to the library's actual
`elimToWidth` result. `links` checks the logical queue wiring, and
`distinct` checks the 18-byte read and scalar RLE1 result. The correct
output is A followed by 212 B bytes with CRC 6aa96892. Interchanging the
labels yields 213 B bytes with CRC 82eb5958. Uniqueness and exact
assignment of destinations cannot replace the exit-row equation.

At width ≤16 all rows are retained, giving only one gap on each axis.
At width 17 either all are kept or a single thick run contains only
one retained row. Thus 18 is minimal for two nonempty gaps on the same
axis. [model.py](model.py) constructs both labellings and compares the
correct output against Rust and libbz2 using this 38-byte input.

```text
425a68313141592653596aa9689200000004003000200021008240b1772453850906aa968920
```

The separation concerns the information in an unlabelled equality.
Constructing terminals in a matching occurrence order can avoid it.
The shipped Rust probe follows the faithful result at end bit 220.
