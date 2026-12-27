# Completeness audit of mibz2 decoding

**Verdict at [b1ae85b5](https://github.com/lmmx/mibz2/tree/b1ae85b5fc506e857441ca9871f6a59bf9b482ae), 27 December 2026.** The verified inversion theorem starts with a
last column and a valid row index. Its conclusion is a fixed-length walk,
or recovery of the BWT input (still RLE1-encoded) on genuine transforms. A separate checked
model extends from **already decoded Huffman symbols** through a block
checksum and a fold over **already ordered jobs**. Neither proves that the
shipped whole-input API consumes exactly the right bits, executes one of
those algorithms and commits exactly the verified output.

[Dependency diagram](GRAPH.md#dependency-graph) ·
[Full theorem ledger](GRAPH.md#full-theorem-dependencies) ·
[Failed implications and replacements](GRAPH.md#counterexamples-that-change-the-statement) ·
[Anneal and parallel research checkpoints](CHECKPOINTS.md) ·
[Baseline inventory](declarations.tsv) · [Reference inventory](published.tsv) ·
[Executed fixtures](results.tsv) · [Library policies](policies.tsv) ·
[Dated evidence](JOURNAL.md)

**Later published models.** At the [13:00 UTC cutoff](CHECKPOINTS.md#concurrent-reference-work)
six reference branches were available. The [independent join](CHECKPOINTS.md#an-executable-join-and-a-smaller-completeness-hypothesis)
now runs from bytes to the emitted prefix and any located error.
[Audit.Join.recovery](OracleCheck.lean) proves agreement with that sequential
model for any sound speculative pool. This shifts the boundary. The models
still need an independent grammar and error policy, actual worker results,
correct output plans and refinement to the shipped code.
[Eight observations](comparison.tsv) out of 1,577 differed from Rust, all
on error kind after truncation. All 45 named fixtures and every
delivered prefix agreed. A separate [476-case table enumeration](CHECKPOINTS.md#small-huffman-table-enumeration)
found full agreement between the joined oracle and Rust.
[Audit.Real.accepts](RealCheck.lean) proves a
nonvacuous sufficient condition for accepting a real one-block stream even
though no pool can meet the original all-level condition.

**New checked path through Open.** [Audit.Marked.clipped](Marked.lean)
starts with an arbitrary column, a valid primary and any split threshold.
It constructs the labelled exchange, cuts at the exact retained width,
wires the stable queues and spells the marked path. The first n bytes
equal the reference walk. Each logical destination has exactly one write.
Empty terminal words, periodic inputs and unrelated cycles are allowed.
[Audit.Marked.block](Marked.lean) connects this to the sibling block
program, preserving RLE1 and CRC failures.

[Audit.Marked.streams](MarkedCheck.lean) substitutes that Open construction
for Plain in the joined reference decoder **on every finite input**.
It preserves the emitted prefix and error, including the reference
parser's discrepancies. The proof also covers the published spiral loop,
a repeated marked cycle and an arbitrary anchor set containing the mark.
The [proof chain](GRAPH.md#the-labelled-exchange) uses the actual
RankGaps split and core elimination. The order and graph operations here
are mathematical functions. The differential tests execute the equal
Plain oracle and compare the Rust paths separately.

Two further interfaces are checked. [Audit.Mirror.sealed](Mirror.lean)
matches the one-based Anneal mirror to labelled Open at every retained
slot, including its word bytes. [Audit.Image.criterion](Image.lean)
characterises which columns can actually arise from a cyclic transform.
`CBCABA` has two equal-length, equally balanced cycles and no preimage.

**From bits to placed output.** [Audit.Payload.item_iff](PayloadCheck.lean)
gives a two-way payload grammar after the raw header, including exact
end bit and EOB. [Audit.Place.direct](PlanCheck.lean) constructs ideal
worker results and derives the actual address list for that model.
For any candidate positions, level guesses, capacity and job permutation,
direct placement with clean retry agrees with the sequential oracle.

The remaining mathematical work includes the actual itinerary rules,
raw header and framing grammar, error priority and the conditions
under which deferred plans have those same lengths and payloads. Establishing
how each Rust path implements those equations is separate. No shipped
Rust source, core proof or external checkpoint was changed.

## Reading the eight stages

The [overview](../../../docs/site/stages/index.md#L216) describes the Open
path. The [graph](GRAPH.md) also covers refusal and other inverse engines.
These are the corrections and qualifications most relevant to correctness.
The later reference proofs are [pinned separately](CHECKPOINTS.md#published-reference-modules).

| Stage at b1ae85b5 | Scope and decisive check |
|---|---|
| [1 · Huffman](../../../docs/site/stages/huffman.md#L51) | Upstream of the inversion argument. There is a small permutation even here. The unary selectors in `100` encode ranks 1,0, choosing tables 1,1. Treating them as table IDs changes the second group. |
| [2 · MTF and runs](../../../docs/site/stages/mtf-and-runs.md#L57) | Nonzero RUNB leaves byte MTF order intact. With alphabet AB, codes [1,2,3] give AAB. A maximal run of 128 becomes 127+1 in the capped representation. Coalesce before classifying it. |
| [3 · Pass 1](../../../docs/site/stages/pass-1.md#L55) | Stable LF on the original column is checked. Preserve the primary inside a thick run, even when both residual pieces are short. Domain rank, image slot and original row are different indices. |
| [4 · Induction](../../../docs/site/stages/induction.md#L83) | Step preservation assumes representation. A stop at width ≤ m is exact with common boundaries. Empty terminals require a word law that permits zero length. |
| [5 · Wiring](../../../docs/site/stages/wiring.md#L59) | Flip inverts the exchange in its coordinates. BA separates flip alone from wired Ψ. [Slots.lean](Slots.lean) supplies the queue conversion. |
| [6 · Chase](../../../docs/site/stages/chase.md#L369) | A single tour need not visit m ranks. Reassemble the marked cycle and repeat or clip to the required byte budget. |
| [7 · Spelling](../../../docs/site/stages/spelling.md#L44) | The tour proof requires a surviving row and offset. A malformed column has a walk, sometimes no encoder preimage. Distinguish recovery of supplied text from agreement with the walk. |
| [8 · Settle](../../../docs/site/stages/settle.md#L62) | Expand counts after clipping. The finalised CRC is affine at fixed length. Even one zero byte has CRC b1f7404b. Prove byte and order equality independently. |

[StageCheck.lean](StageCheck.lean) checks the selector, RUNB, cap and
zero-byte facts on the published definitions. [routes.py](routes.py)
constructs the streams. The selector example has 50 width-three literals
followed by EOB in the next group. The first table has width two.
Rust reports end bit 361. The resulting 434 bytes agree with libbz2.
The [overview's bridge status](CHECKPOINTS.md#anneal) is also superseded.

## Reproduce

For the shortest review path from the repository root, start with
[Interfaces.lean](Interfaces.lean) and the independent binary model.
The module imports just Inversion and AnnealBridge. This path needs no
reference-branch objects. With the baseline Lake dependencies installed

```sh
python3 -B research/explorations/decoder-completeness-audit/model.py
(
  cd research/lean-bwt
  lake build LeanBwt
  lake env lean -DwarningAsError=true ../explorations/decoder-completeness-audit/Interfaces.lean
)
```

For the complete replay at this branch head, use the repository Lean
toolchain (4.37.1 with the checked-in Lake manifest), Rust/Cargo, Python 3.10+
with bz2, shared libbz2 and the bzip2 command. I used x86-64 Linux,
Rust 1.90.0 and the pinned 1.99.1, Python 3.12 and bzip2 1.0.8. Cargo used the locked default
features and an additional build with trace for direct route observations.
These were debug builds. The 46 tests passed with both compilers.
With a fresh Lean checkout fetch the dependency cache first.

```sh
(cd research/lean-bwt && lake exe cache get)
d=research/explorations/decoder-completeness-audit
"$d/run.sh"
cargo test --locked --lib -- short_cycle periodic open_and_fallback_routes \
  front_ranks_is_the_first_pass settled_ranks_ speculative_candidates \
  refuse_after_writing runs_across_tiles false_candidates_stay_exact \
  wire_and_wire_xor_overflow_and_epoch_boundaries wire_and_wire_xor_small_and_span_boundaries \
  recovery_matches_error_kind_block_and_bit bits::tests:: block::tests:: \
  rle::tests::edge_runs_at_every_offset rle::tests::low_alphabet_interference \
  rle::tests::random_blocks rle::tests::tile_boundaries rle::tests::two_runs_at_every_seam_offset \
  crc::tests::pieces_make_the_whole crc::tests::clean_rle1_v6_matches_bytewise_and_prefix \
  malformed_and_truncated_parity refuses_or_matches_on_malformed_input \
  empty_streams_and_short_destinations
```

To include the six snapshots, 1,577 comparisons, the 476 table cases and
the payload grammar, labelled Open and placement proofs, follow the
[fetch instructions](CHECKPOINTS.md#published-reference-modules) and run
`"$d/run.sh" --published`. It includes the baseline checks.

The last Cargo command ran 46 targeted library tests. The script builds the library,
links a separate [probe](probe.rs), runs the fixtures and exhaustive model,
builds LeanBwt, and checks the independent Lean files with temporary oleans.
It also recompiles the required sibling decoder-algebra files without editing
them. The axiom check passed for all 209 baseline and audit declarations
and 183 more in the published replay. Printed
proof dependencies were subsets of propext, Classical.choice
and Quot.sound. The library has an unrelated unused simp argument warning in
Primitives/Catalogue.lean. [Receipt checking](CHECKPOINTS.md) uses two additional
pinned Git objects. No inference here depends on a build badge.

[Cases](cases.py) writes tiny independent streams using fixed-width canonical
codes, explicit MTF/run encoding, checksums and framing. Named cases return
bytes, so individual reproducers need no binary fixtures. For example

```sh
(cd "$d" && python3 -B -c 'from cases import fixtures; print(dict(fixtures())["nonimage"].hex())')
(cd "$d" && python3 -B -c 'from cases import nested; print(nested()[1:])')
python3 -B "$d/model.py"  # mathematical checks alone
```

The [45 whole-input cases](results.tsv) report length, up to eight prefix bytes in hex and computed CRC,
or the error with Rust block and bit indices. The harness compares full bytes before
accepting a run. It checks Rust decode, decode_parallel(2) and decode_with for Plain, Segmented,
Cells and ForcedOpenCells. A wrapper may decline internally. These comparisons
are not path coverage claims. `lib-first` calls BZ2_bzBuffToBuffDecompress
on the first stream alone. Python bz2 handles concatenation. Direct placement
tests explicitly enter the public testable contiguous functions, independent
of the wrapper's route choice. Keep Python assertions enabled.

[Route checks](routes.py) use a [second probe](routes.rs). Starting
after a BZh header it calls read_item, checks the exact EOB bit cursor
against the independent writer, checks the materialised column and counts,
and feeds runs::front records directly to both OpenCellsOf variants. It
compares their full **pre-RLE1** output to Plain and the Python walk.
In [routes.tsv](routes.tsv), takes-runs is the separate symbol-based gate.
The next two columns use each kernel's trace flag, set on Open success.
They describe these direct calls only. For example, BA would miss the
symbol gate, and forcing Open directly still returns AB. On all 642 small
pairs normal Open declined, its fallback succeeded and forced Open succeeded.
Both variants reached Open for mark-17, equal-gaps, reverse-35, lanes-272, straddle and skip.
EOB as symbol 50 or 51 gave end bit 306 or 309 respectively.

[Prefix checks](prefixes.py) compare all 269 byte prefixes of seven
short inputs, retaining inclusive byte-length ranges of identical
observations in [prefixes.tsv](prefixes.tsv). These include successful
shorter streams and repeated prefixes shared by different fixtures.

### Cross-check the three library policies

After the baseline script, the same 1,577 observations can be compared
without fetching the reference branches. From the repository root

```sh
d=research/explorations/decoder-completeness-audit
python3 -B "$d/policies.py" "${CARGO_TARGET_DIR:-target}/debug/audit-probe" | diff -u "$d/policies.tsv" -
```

[policies.py](policies.py) compares full bytes from Rust decode, the
direct one-stream C API (system libbz2 1.0.8), Python 3.12.14 bz2.decompress
and a deliberately stricter loop over BZ2Decompressor. The loop requires
at least one complete stream, keeps consuming unused_data and rejects a
failing or incomplete suffix. It leaves all block decoding to the library.

* Rust accepted 651 observations (636 distinct inputs). Both Python
  variants agreed on every output byte. The C call stopped at A instead
  of AB on the two observations of the same concatenated pair.
* Python bz2.decompress accepted 14 more observations. Eight were the
  empty slice, one had trailing junk, one had a bad CRC in a second
  stream and four had the randomisation flag set.
* The stricter loop removed the first ten differences. The remaining
  four observations are two distinct inputs. Toggling bit 112 on
  `single` or `partial-cycle` gives A or ABA under the library and
  Randomised under mibz2. The former repeats as a named fixture
  and as its own full-length prefix.
* For 35 incomplete second streams the C call returned the complete
  first A. Both Python policies and Rust rejected the whole input.

[policies.tsv](policies.tsv) groups these results by acceptance.
This is separate from [comparison.tsv](comparison.tsv), which tests
the joined Lean parser against Rust including located errors and
prefix bytes. No equivalence of error taxonomies with libbz2 is assumed.

## Separating witnesses

Origins and bit offsets are zero-based. A column is **nonimage** if no text
has that cyclic last column. A nonimage column can occur in a stream the
decoders accept. Mutants below deliberately break a claimed implication.
They do not assert that Rust makes the corresponding mistake.

### Inversion, origins and elimination

* **Periodic.** AA has identity LF, hence two singleton orbits. Origin 1
  misses the nonempty prefix [0,1) yet still gives AA. At origin 0 with
  only row 0 retained, one visit emits only A. With all rows retained,
  stopping at the first return still gives only A. BBAA at origin 1 gives
  ABAB by repeating a two-cycle. Stable sorting preserves rotation values,
  not a prescribed row-number decrement inside ties. [Audit.any_sort](Interfaces.lean)
  covers any monotone rotation permutation and its corresponding origin.
* **Nonimage.** For two distinct letters the only cyclic last column is BA.
  AB at 0 yields AA, at 1 yields BB. Substituting retained row 0 for the
  missed origin changes bytes. ABA at 1 follows Ψ = [0,2,1] and emits ABA.
  The orbit length need not divide n. Take the last partial lap. A genuine
  BA at origin 1 also needs its offset if only row 0 survives. Starting
  there at offset zero rotates BA to AB. The spelling page's universal
  statement needs the start hypotheses of tourReadout_eq_walk.
* **Identical periods and counts still fail.** `CBCABA` has two
  three-cycles. Every six-byte walk uses each letter twice. The first
  two rows give ABCABC and ACBACB. Re-encoding gives CCAABB and BBCCAA
  respectively. Neither is CBCABA. [Image.lean](Image.lean) checks the
  permutation, periods, multiplicities and impossibility of a preimage.
  [Cycles.lean](Cycles.lean) proves the [exact criterion](GRAPH.md#cyclic-image).
  [images.py](images.py) excludes every shorter column up to increasing
  renaming. At binary width ten the first such example is BBABAABAAA.
  All [26 origin tests](images.tsv) on these three columns agree in Rust
  and libbz2. Normal Open declined, forced Open succeeded. These are
  decodable streams outside the cyclic encoder image.
* **Elimination.** A single width-two self-closing interval with target one
  leaves zero, not one. A width-one label-zero mirror state is WellFormed
  but stalls at target zero. Audit.overshoot and Audit.sentinel check these.
  [Audit.exactCut](Cut.lean) proves the sufficient common-boundary rule.
  At threshold 16, A repeated 17 times with origin 8 must retain that
  singleton. Both residual width-eight fragments remain thick. Keeping
  only originally thin runs gives zero survivors. Reclassifying fragments
  gives 17. Here the surviving row is **8**, its rank **0**. After RLE1
  this block produces 209 A bytes. [Audit.admission](Admission.lean) proves
  the actual RankGaps.count formula indexes the primary in the strictly
  ordered retained rows for **every** threshold and in-bounds primary.
  Conversely its mark is out of range on every out-of-bounds primary.
* **Empty words.** Even one retained A gives two distinct terminal nodes
  of width one carrying empty words in the auxiliary exchange. Its sealed
  excursion is empty. Appending the retained A gives the actual edge.
  The positive-word premise of elimToWidth_represents fails at entry.
  Audit.weighted proves the path law without it.
  Equal-size gaps also require distinct occurrence IDs. Audit.repeated_gap
  checks duplicate node values on A B^17 A. Audit.boundaries proves both
  terminal prefix widths equal the thin count for either arena convention.
  These issues arise even in unbounded lists.
* **Equal gaps, different texts.** [GapLabel.lean](GapLabel.lean) checks a
  shortest repeated-gap example at threshold 16. For the genuine column
  B¹⁷ A, origin 0, the retained rows are 0 and 17. Swapping just the two
  domain gap IDs in the bottom prefix preserves both unlabelled orders,
  every width and word, well-formedness and both boundaries. The real
  elimination loop stops at width two in both cases. Correct wiring emits
  A B¹⁷. The swap emits B¹⁸. Both settle to 213 bytes with different first
  bytes. This [identifies the missing condition](GRAPH.md#gap-identity)
  on top of RankGaps.arena_eq. Rust, including both direct Open paths,
  and libbz2 agree on the correct output.

### The symbol-list boundary

The three examples here are synthetic inputs to helpers. A legal in-use
bitmap cannot express duplicates or out-of-byte entries. A successful
Huffman reader must supply EOB. These preconditions are mathematically
relevant even when all buffers are unbounded.

* **Missing end.** With alphabet [65] the model rejects symbols [0] as
  missingEnd. Rust mtf_scalar returns Ok(0), with an unflushed run. With
  [0,2] it returns one A. The Rust routine relies on the parser. Conversely
  the mathematical front ignores any suffix following that EOB.
* **Maximality.** With alphabet [65,65], symbols [0,0,0,0,2,0,3] give
  consecutive runs A^15 and A^2. Splitting the records separately retains
  17 rows at threshold 16. Recounting from the same expanded bytes retains
  one. This is the shortest column where a distinction at threshold 16 is
  possible. [Audit.maximal and Audit.prepared](SettlementBridge.lean) prove
  that a duplicate-free alphabet suffices to make the model produce exactly
  the maximal run list and the correct primary split. Each MTF move permutes
  the table and takes a genuinely different head. The synthetic Rust probe
  independently confirms the 17-byte column.
* **Byte range.** The natural-number model accepts [321] with symbols [0,2]
  and its settlement accepts the resulting literal with the CRC of A. A
  successful comparison cannot supply the missing hypothesis that every
  table entry came from the byte map.

### Wiring and order

* **Flip alone.** With BA all kept, the stable queue is [1,0]. Terminal
  induction maps image slots to equal-numbered domain ranks. Using that
  inverse directly as a domain successor gives identity, hence AA at 0
  even with the correct edge labels. Actual Ψ swaps, giving AB. The wiring
  page's inverse identities apply to their own coordinate system. The queue
  converts back to domain rank. Successor bijectivity alone is insufficient.
  The same BA has two literal successors in descending order, across
  different F buckets. The same-bucket hypothesis in LiteralMonotone
  is essential to the page's no-descent statement.
* **Queue order.** ABA with all rows kept and origin 0 has A ranks [0,2].
  Reversing ties preserves counts and bijection but changes AAA to ABA.
  A 16-bit rank alone cannot distinguish 0 from 65536. The allowable
  sparse sequence [0,131073] has increasing lows [0,1] despite skipping
  an entire epoch. Cuts [0,1,1,2] recover both. Audit.epoch requires
  correct cuts, including equality at a fence. Audit.fifo proves the flat
  queue builder pairs every retained byte with its domain rank, in order.
  This is distinct from reconstructing a stored low half.
* **Real queue boundaries.** In `skip`, B (A^16 C^16)^4096 B C has all rows
  kept and exactly those two B ranks. The 117,064-row orbit from 0 visits
  both. In `straddle`, take the first 65,535 letters of (B^16 C^16)^2048
  and append AA. The A run crosses the fence, and both A ranks are on the
  737-row orbit from 65,535. The correct expanded lengths are 659,773 and
  234,820 respectively. Rust and bzip2 agree byte for byte. The shipped
  outq.rs uses 1,008 usable ranks with stride 1,024. The Pass 1 page's
  512 refers to another layout. The cap-128 case tests a maximal run
  stored as 127+1. Treating that final record in isolation would
  incorrectly keep its last row in addition to primary zero.
* **Concatenation.** BAA, origin 1, retained set {1}, reads ABA. Reversing
  the joined words gives BAA. This is an abstract mask. At threshold 16
  use B^17 A^18, origin 0, which keeps only row 0. The correct text is
  A followed by 17 copies of AB. The reversed mutant moves the double A.
  At least two different removed letters are needed for this mutant.
  At width 34 the only two thick runs are 17+17, with identity or two-cycles,
  so no such excursion can contain both letters before returning. Width 35
  suffices. This concerns the split rule, not all production route gates.
* **A source correction.** Observability/Pass1Induction.lean attributes
  witnessL2 to 00110010 at limit 1. Stable order gives the two 00 strips,
  the thin 0, the 11 strip and the thin 1. Gaps are [0,0,1,1], not
  [1,0,1,0]. Audit.image_correction computes both examples with primary
  in a singleton. Audit.corrected_separation verifies that dropping zero
  gaps still loses trace information. The original theorem over two
  structures remains true. The header's buildAuxIET_eq_of_gapProfile and
  elimCost_eq_of_gapProfile are not named theorems at this pin.
  pass1_thinRuns_unobservable starts with a supplied profile and an observer
  factoring through it. It says nothing about erasing FIFO order for wiring.

### Settlement, acceptance and delivery

* **RLE1.** AA and AA independently finish. Their concatenation is an
  unfinished quartet. A fourth A requires a count even at EOF. Count 0
  emits four, count 65 emits 69, count 255 emits 259. Consume the count
  exactly once even when it equals the letter. Clip the walk before
  settlement. Carry state across words and reset it across blocks. Two
  blocks AAA and A are valid. Four bytes is the earliest count obligation.
* **CRC.** ABCDE and hex 40468259f2 both have CRC c9421a8c, so even a
  one-block footer and exact length do not prove output equality. Their
  XOR is the degree-32 generator 0104c11db7. A nonzero fixed-length
  difference of at most four bytes cannot be divisible by this polynomial
  after shifting by 32, since its constant coefficient is one. Five is
  minimal at equal length. This directly challenges the universal rejection
  comment in open.rs emit. bad-block has a consistent stored footer but
  wrong expanded data checksum. bad-footer isolates the opposite failure.
  swapped-fold rejects a valid pair of block CRCs folded in reverse order.
* **Parsing.** A single A with 18,003 selectors decodes, with zero it fails.
  Surplus selectors still occupy bits. The 24-bit primary 1 on one row
  passes the coarse header bound but fails after expansion. Nonzero final
  padding in the padding case is accepted. A one-byte randomised example
  succeeds in libbz2 but Rust returns Randomised. Appending x to a valid
  stream succeeds under Python's trailing-garbage policy but Rust returns
  TrailingData. The direct library call stops after A on concatenated A,B.
  Rust and Python return AB. An empty stream is legal, a zero-row
  block fails. State the policy before claiming equivalence.
* **Oversubscribed Huffman table.** The [36-byte AA stream](CHECKPOINTS.md#an-accepted-overfull-code-table)
  selects [2,1,1]. Its Kraft sum is 5/4. RUNA cannot fit its nominal
  width. RUNB and EOB work. [Audit.Codes.decode_iff](CodeCheck.lean)
  proves exact matching for every returned symbol with bounded lengths.
  A global Kraft inequality is unnecessary for this decoder contract.
* **Huffman cursor and syntax.** In switch-51 the first selector covers
  50 data symbols. Selector 1 then chooses a table with width three for
  EOB. With the unchanged table and selector 0 the end bit is 309.
  Changing both gives 311 with identical column and decoded output.
  Removing the second selector fails. An out-of-range 18,003rd selector
  fails even though its group is never needed. The unused second table
  still needs valid lengths. In delta-loop the initial length goes
  2→3→2. Delta-dip has the same final length via 2→1→0→1→2 and is
  rejected. The net delta alone loses information. Literal-256 uses
  the full alphabet to encode one ff via MTF symbol 256 then EOB 257.
  Dropping the compact symbol patch would turn 256 into RUNA and give 00.
* **Error order.** Corrupt B's block CRC after a correct A. Within one
  stream Rust reports block 1 at bit 208. As two streams it reports
  block 1 at bit 320. Python bz2 returns just A in that latter case.
  Direct libbz2 on the second stream returns −4 and bzip2 -dc exits 2
  on the concatenation. With two bad blocks Rust reports block 0 at bit
  32. The probe checks the whole Error value on all rejected fixtures
  across serial, parallel and decode_direct_within at limits 0, 1 and
  1024. Zero skips the attempt. A parallel worker's earliest completion
  cannot replace the earliest input failure.
* **Precedence.** At length zero Rust reports Empty. A BZh1 header plus
  one to five x bytes gives Truncated, while direct libbz2 already
  gives a data error. At six x bytes Rust reports BadBlockMagic. A
  randomisation bit seen at length 15 suffices for Randomised in this
  block. One to three bytes of a second BZh1 after a complete first
  stream produce TrailingData. A complete second header with no block
  gives Truncated at bit 320. The bad-block fixture reports BlockCrc
  from length 26 even without its footer.
* **Scan and range errors.** A scanner can return a complete span and
  finish cleanly on a bad primary or checked-block mismatch. On the
  [26-byte prefix](CHECKPOINTS.md#same-whole-decoder-different-range-errors)
  with an invalid primary, Rust reports RangeOvershoot at end bit 33,
  then BadOrigPtr if asked through 208. The joined oracle reports
  BadOrigPtr for both requests. [Audit.Ranges.separation](RangeCheck.lean)
  shows that even equality of *all* sequential observations would leave
  range behaviour undetermined.
* **Reader completion.** A capacity-two read on two one-byte blocks
  returns only A. The combined-block model gives AB and considers the
  schedule complete. The [forced pool](CHECKPOINTS.md#when-does-a-read-schedule-finish)
  exposes Empty on an initial zero-capacity read, earlier than the other
  two paths. The prefixes and errors after draining agree.
* **Speculation.** In the 152-byte nested fixture, bits [950,1126) are a
  real, separately CRC-valid one-byte block inside the outer Huffman payload.
  decode_blocks returns A there. Whole decoding emits 27 bytes starting
  14895115. Even local success cannot certify a boundary. A 72-byte direct
  attempt refuses and the budget wrapper retries successfully. This example
  demonstrates reachability, without a shortest-stream claim.
* **A shorter genuine transform.** [compact.py](compact.py) reduces this
  to [60 bytes](CHECKPOINTS.md#two-successful-items-one-stream-boundary).
  The outer item [32,398) emits 592 bytes. Its 592 rotations are distinct
  and its primary is 5. The inner item [218,394) emits the single byte 1b.
  Both pass CRC. Rust `scan` reports only the outer item, while
  `decode_blocks` succeeds on either range. Even capacity 1,024 leads
  to refusal and successful retry. [NestedCheck.lean](NestedCheck.lean)
  proves the inner decode, scanner membership for every worker count and
  the outer cursor advance. Minimality is scoped to this equal-width writer.
* **Fallback and exact placement.** On two one-byte blocks, capacity one
  gives None with a written 41. Capacity two gives Some(2) and 4142.
  A one-byte bad-footer attempt also leaves 41 on refusal. Those bytes
  are private speculative state. Retrying by appending would duplicate a
  prefix. With expanded lengths [1,69,1] the exact starts are [0,1,70],
  not [0,1,6] from pre-RLE lengths. The 72-byte buffer holds 71 valid
  bytes ending B and an untouched cc canary in this run. In all six
  completion orders, the wrong starts hit slot 6 twice and miss slot 70.
  Their two possible corrupt results are checked by model.py. Disjoint complete
  intervals assigned in completion order can still yield BA instead of AB.
  Audit.completion proves the abstract write result under arbitrary
  interleaving given exact address assignment. It does not supply a
  correct plan or bound the physical writes of a speculative attempt.
  [PlanCheck.lean](CHECKPOINTS.md#deriving-speculative-addresses-and-retry)
  proves how to obtain the addresses from common worker replies and checks
  a real one-byte stream with a duplicate candidate and a wrong level.

[model.py](model.py) compares every nonempty binary column of length 1–7
and every nonempty retained mask against independent forward stepping,
including every edge and all marked reads. There were 21,590 graphs and
72,818 reads. The LIFO and reverse-join mutants first disagree at n=3
in this search. Through length six, all 642 column/origin pairs were also
encoded. The 602 successful RLE inputs decoded in one stream to 16,688
bytes. The 40 unfinished cases were checked separately against libbz2 and
Rust. Three longer compressor round trips cover periodic, all-byte and
large-expansion inputs. These finite checks cannot prove unbounded
correctness or imply that every internal route was exercised.
