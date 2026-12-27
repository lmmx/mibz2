# External evidence · 2026-12-27 UTC

## Anneal

I inspected the trial at
[c0ead177d9d876f5e3b97d5b10f100faf3d9ad42](https://github.com/lmmx/mibz2/tree/c0ead177d9d876f5e3b97d5b10f100faf3d9ad42/research/explorations/elimination-chain-production/anneal).
The [overview, line 222](../../../docs/site/stages/index.md#L222)
describes the parent ad6bd04c0, where Bridge.lean has three holes at
229, 259 and 295 and is excluded from the receipt. [The trial journal,
sections 9–10](../../../docs/journal/2026-12-19-anneal-trial.md#L255)
records both states. At c0ead177d the bridge is included, all three holes
are closed and `elimLoopBridgePost p` appears in `Spec.property`.
The recorded replay count goes from 7,890 to 8,104. These commits
select the same 18 bodies out of 28 required bodies. Ten more required
bodies are constants or derived Clone. Five additional required census
entries are struct/impl owners without bodies. The [receipt checker](receipt.py)
compares the two snapshots and checks the newer source bindings.

```sh
git fetch --no-tags origin ad6bd04c06062521ff2571cbf2544fb714f10ca6 \
  c0ead177d9d876f5e3b97d5b10f100faf3d9ad42
python3 research/explorations/decoder-completeness-audit/receipt.py
```

The later JSON SHA-256 is 9f031a35a61df34ab000e97476e4b4bed6aa62899231947fe3127ffa191d5e11.
The script compares the recorded digests with the trial Rust source, all
eight project Lean files and the baseline mirror. The identical mirror has
SHA-256 15228800904b040890710bc9dbe469022c8d2a16228664839a668c596a133070.
The receipt reports selected_unit_verified, 18 bodies including
eliminate_narrow_raw, empty taint and sorry lists, con-ron replay of 8,104
declarations. These are reported receipts. I checked binding and statement,
without replaying MIR verification.

* In proof/Spec.lean:249–275 ArenaRepresentsWordIET includes well-formedness,
  positive in-bounds active labels, both linked orders, decoded tape and
  logical width m+left. It does **not** identify the input with an LF
  permutation or establish the primary, terminal or queue semantics.
* At 694–743 elimLoopBridgePost is in property. It assumes valid entry,
  distinct allocations, limits, arena/tape/word/list invariants and a
  flushed relation. The conclusion exhibits a returned BehaviorV2.
  Only a false failure flag guarantees zero remaining and representation
  of the mirror result. It does not rule out refusal, prove successful
  restart, or by itself quantify over every deployed execution.
* AnnealBridge.toWordIET_step and toWordIET_elimToWidth transport the
  one-based mirror under well-formedness. mirror_step_represents and
  mirror_elimToWidth_represents additionally need the semantic representation,
  the loop corollary also positive words. Even ofColumn must be renumbered
  before using the mirror. Audit.mirror_read demonstrates the stronger
  represented-state interface with a surviving mark. For terminals use
  toWordIET_elimToWidth and the weighted result instead.
* The trial source digest is 14b74214875b7e4e9da677f0527df7c7ec1e75a74338ea39a993c46b0e3cab08.
  The receipt assumes faithful compiler capture and an experimental little-endian
  profile with no aliasing model. Source-to-deployed-binary correspondence is
  explicitly deferred. The baseline has no eliminate_narrow_raw in src.
  No equivalence to the shipped dispatch, batched loop, sealing or retry
  follows from byte equality of the Lean mirror.

[Mirror.lean](Mirror.lean) now supplies the one-based mathematical state
for the actual RankGaps split with occurrence labels. `Audit.Mirror.initial`
discharges the well-formedness, active-label bound and total-width clauses
of ArenaRepresentsWordIET, taking nodes = count.nodes + 1 and left = n.
`Audit.Mirror.sealed` identifies the mathematically eliminated state at
width m with [Marked.sealedMap](Marked.lean) on every retained slot,
including its word bytes. This is an extensional result. It leaves open
the representation of both orders in links, the actual tape and word
fields, the other entry hypotheses and the success flag. These proofs
use the baseline mirror, independently of the receipt.

## Concurrent reference work

**Evidence cutoff, 27 December 2026 at 13:00 UTC.** The origin query
below still listed exactly the [six reviewed heads](#reading-the-six-published-claims),
with master at b1ae85b5. An integration hold at aa7586bd5 named
`research/lean-bzip2-integrated`. No such research head was published at
the cutoff. Results about the byte-stream join and the no-body theorem
refer to the six pins in this report. They make no claim about a future
revision that changes the parsers.

I used origin refs and read-only blob inspection. A hold describes intended
work. A released hold is also insufficient evidence of a proof. The following
checkpoint names were obtained from the leases, including superseded ones,
under `research/lean-bzip2-`.

| Area | Challenge to apply to an actual checkpoint |
|---|---|
| frontend | Excise EOB suffixes, check 18,003 selectors, partial final group, byte padding, randomised flag and final primary bound. Equality of a code table is weaker than cursor and error agreement. |
| backend, inversion-engines, inversion-routes | Exercise AB at either origin, ABA and a tied AA origin. Establish a successful alternate route without assuming the column is in the encoder image. |
| cells-lanes-coop | Require a proof that cuts follow links and assemble only the marked cycle. A supplied correct itinerary eliminates the scheduling question by assumption. |
| rle1-crc, backend-rle1-crc, interval-rle-settlement | Require exact count consumption at seams, dangling quartet rejection and clipping before settlement. Separate correctly computing a checksum from inferring the bytes from it. |
| parallel-streams, parallel-placement | Test the nested valid block, footer failure after writing, unequal lengths and rejection after an accepted prefix. List equality for preordered jobs alone does not suffice. |

At 10:16 the query below returned no research heads. At 10:25 the
backend head below was published. I assign no theorem credit to holds.

```sh
git ls-remote --heads origin 'refs/heads/research/lean-bzip2-*'
```

### Backend published at 10:21

I fetched [5ce36cdb1ccc39c189e7a67f42c7017cbae58cb3](https://github.com/lmmx/mibz2/tree/5ce36cdb1ccc39c189e7a67f42c7017cbae58cb3/research/lean-bwt/LeanBwt/BackEnd)
by object ID and built the unchanged Error.lean and Rle1.lean against the
pinned dependencies. This commit adds those two files only. Both compiled
with warnings treated as errors. [BackendCheck.lean](BackendCheck.lean)
imports them in isolation. All its printed axiom lists were subsets of
propext, Classical.choice and Quot.sound. From the root after run.sh

```sh
git fetch --no-tags origin 5ce36cdb1ccc39c189e7a67f42c7017cbae58cb3
research/explorations/decoder-completeness-audit/backend.sh
```

**Credit.** Error.lean proves header level bounds and valid BZh construction.
Rle1.lean proves scalar suffix decoding, run finding including error agreement,
exact length given successful find and decode, an in-place list transformation,
saturating chunk semantics, a list seam lemma and a constructive encoder
round trip. In particular `unrleInPlace_eq_unrle` is a nontrivial equality
over all byte lists. The length theorem at line 383 is
`planLength_eq_unrle_length`, not the header's `plan_length_eq`.
There is no declaration `planRle1`. My `Audit.Backend.agree` connects the
reference to the older `unrleList` for all lists of UInt8 by mapping bytes
to naturals and errors to none. This extends the checked RLE edge of the DAG.

**Where the conclusions stop.**

* **Requests.** Rle1.lean:934 proves take/drop and spacing preservation.
  At 1079 the sum of chunk sizes need only be **at least** the output
  length. This is sufficient for the saturating list operation. Rust
  `Expand::fill_next` also reports failure if the destination is longer
  than the remaining output. Request [2] on [65] returns [65] in Lean.
  The exact Rust source at rle.rs:327,434–489, compiled separately because
  the type is private, returns false and leaves [41,cc] in hex.
  `Audit.Backend.fit` proves that every request yields the requested
  length iff their sum fits the remainder. `exact_requests` proves that
  full requests **and** whole-output equality hold iff their sum equals
  the decoded length, given a successful plan and decode. Partial writes
  and an incorrect return flag remain possible in an implementation
  until a refinement proof excludes them.
* **Restart.** Rust rle.rs:349–416 uses a different branch if shift > n.
  The checkpoint at 550 implements the shifted transform without that
  branch, width bounds or tiled CRC. The first complete group can already
  separate the control flows. For [65,65,65,65,7] n is five and shift is
  six. At count six shift is exactly five. `shift_refusal` checks the
  arithmetic and the eleven-byte result at seven. Whole Rust and libbz2
  decode both fixtures correctly. Which production caller enters the
  routine is a separate question.
* **State on errors.** The result type omits the output buffer on error.
  The public Rust scalar routine accepts a pre-existing vector and appends.
  With an empty destination and input BAAAA it returns RunUnfinished
  leaving B. No partial output can be recovered from the Lean error alone.
  This is relevant to scratch reuse, without implying public exposure.
  DecodeError also uses optional naturals for Rust u64 locations and a
  string for the I/O error kind. The matching variant list supplies
  neither the representation relation nor first-error selection.
* **Encoding.** Rle1.lean:1310 caps a run at 259. `unrle_rle1Encode` proves
  a left inverse. Equality with libbzip2's encoder would be stronger.
  `encode256` computes the pre-BWT bytes 41414141fc for 256 copies of A.
  Reading the compressed output of bzip2 1.0.8 via the direct route probe
  gives 41414141fb41. At 259 copies it gives 41414141fb4141414100.
  Rust and libbz2 accept both run conventions.
* **Seams.** `cross_seam_bits` is a correct identity on two arbitrary
  masks. `hasRle1Quartet_append` decomposes the byte-list predicate.
  Relating the actual masks, input windows, first and last partial
  regions and any CRC prefix to that predicate is still required.

## Separate older witness branch

At [7271eb73](https://github.com/lmmx/mibz2/blob/7271eb73d0847b17bae19adabd93345d6aa18ff1/research/lean-bwt/LeanBwt/Counterexample/Witnesses.lean)
(20 December), I rebuilt SmallDec and Witnesses over the baseline library.
This branch is separate from both the baseline and the concurrent decoder.
The useful `walkOrbit_periodic_eq` is stronger than an image-only repetition
rule. It covers partial laps for any map with a positive return p ≤ n.
Still show that the reported p really returns to the mark. The name
`cycleCover_gap_witness` denotes the arithmetic proposition
`2 * 4 = 8 ∧ 2 < 4`. It does not construct a cover.

The line 313 description of `unrleScalar` suggests a scalar decoder. Outside
the clean domain it discards the repeated quartet and the count, emitting
nothing. The theorem `unrle_clean_eq` on clean lists remains correct. These
two kernel checks at the first possible complete run distinguish it from
the settlement model and both shipped decoders (fixture count-0).

From the repository root after run.sh, on Linux with GNU cp

```sh
git fetch --no-tags origin 7271eb73d0847b17bae19adabd93345d6aa18ff1
(
set -eu
cd research/lean-bwt
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/LeanBwt/Counterexample"
cp -as "$PWD/.lake/build/lib/lean/LeanBwt/." "$dir/LeanBwt/"
export LEAN_PATH="$dir:$(lake env printenv LEAN_PATH)"
for f in SmallDec Witnesses; do
  base="$dir/LeanBwt/Counterexample/$f"
  git show "7271eb73:research/lean-bwt/LeanBwt/Counterexample/$f.lean" >"$base.lean"
  lean -R "$dir" -o "$base.olean" "$base.lean"
done
cat >"$dir/probe.lean" <<'LEAN'
import LeanBwt.Counterexample.Witnesses
import LeanBwt.Observability.ChaseSpelling
open LeanBwt.Counterexample LeanBwt.Observability
example : unrleScalar 1 [65,65,65,65,0] = some [] := by decide +kernel
example : unrleList [65,65,65,65,0] = some [65,65,65,65] := by decide +kernel
#print axioms LeanBwt.Counterexample.walkOrbit_periodic_eq
#print axioms LeanBwt.Counterexample.unrle_clean_eq
LEAN
lean "$dir/probe.lean"
)
```

## Published reference modules

The following are independent snapshots, with paths relative to
`research/lean-bwt/LeanBwt`. Rebuild by immutable object ID. These commands
do not check out the reference branches. GNU cp is used for temporary links.
The second command includes the whole baseline replay.

```sh
git fetch --no-tags origin \
  5ce36cdb1ccc39c189e7a67f42c7017cbae58cb3 \
  64f260b81a161444820f1802925fd99bb52ee293 \
  41cb75bd7d8f63d2d8b937ee30c6f0a884a27f7c \
  3b112f47b49053dbc5f8f5ce4bb8f034e5c7f2e0 \
  3b48363b95d29ebe8f919c649c2fbd8a594a7aff \
  2799b783390d6c1f68a1dd2d522e93f289b82487 \
  bcfe776e036a87fcffa8ce3f4ff48ddb54fd36a9 \
  e52952eb1e1797b7f48c4639b8db3431db8af052
research/explorations/decoder-completeness-audit/run.sh --published
```

[The replay](published.sh) uses the first backend SHA for Error and Rle1,
the second for Crc32, then checks those bodies against the third and imports
the additional modules. It builds the other tranches from their individual
commits into a fresh tree. This checks that the cited definitions coexist.
It does not use the changed umbrella import lists, run other agents' scripts
or imply a merged reference decoder. It also exercises the [range API](ranges.rs).

### Reading the six published claims

I compared the PR descriptions and head SHAs on 27 December at 12:01 UTC.
All six had base b1ae85b5. The immutable objects above pin the statements.
The qualifications below apply even if a branch title describes the shipped route.

| PR and reviewed head | What the proof warrants |
|---|---|
| [4132](https://github.com/lmmx/mibz2/pull/4132) · 2799b783 | The primary rejection iff is unconditional. Correct bytes on a valid primary require sound fast paths. The [one-byte wrong success](CellsCheck.lean) isolates this difference. |
| [4133](https://github.com/lmmx/mibz2/pull/4133) · e52952eb | A fallen-back prefix is recoverable in the model. Excluding a short replay in src/read.rs:95 or src/pooled/par_fused.rs:600 needs the actual reader and delivered count to implement it. [RealCheck.lean](RealCheck.lean) rules out the global completeness premise on an ordinary stream. |
| [4134](https://github.com/lmmx/mibz2/pull/4134) · 41cb75bd | The body parser remains a parameter. The 15-byte flag case separates the surrounding parser's error order from Rust independently of that parameter. |
| [4135](https://github.com/lmmx/mibz2/pull/4135) · 3b112f47 | Exact overrun-first precedence as described fails on the 20- and 24-byte examples. Successful block results stand. `deltaEntry_eq_readLengthsRef` specifically covers an in-bounds eight-bit window with the intermediate lengths in range. |
| [4136](https://github.com/lmmx/mibz2/pull/4136) · 3b48363b | Plain/backward walk equivalence covers arbitrary columns. Shipped-route equivalence quantifies over proof-carrying attempts. [GapLabel.lean](GapLabel.lean) separates an equal initial view from a correct representing graph. |
| [4137](https://github.com/lmmx/mibz2/pull/4137) · bcfe776e | Local spiral iteration is exact. Its stop agrees under [two boundaries](SpiralCheck.lean). Both settlement compositions have source and spelling premises. Interval editing also needs its count guards. |

### Parallel placement and recovery

[d528ad82](https://github.com/lmmx/mibz2/tree/d528ad82a3840d7a1bf54d73beffef7035e1ac0d/research/lean-bwt/LeanBwt/Parallel)
and [e52952eb](https://github.com/lmmx/mibz2/tree/e52952eb1e1797b7f48c4639b8db3431db8af052/research/explorations/lean-bzip2-parallel-placement)
differ only by the write-up. [ParallelCheck.lean](ParallelCheck.lean) imports the latter.

* **A quantifier matters.** SpeculativeRecovery.lean:503–507 defines
  `SpecPool.IsCompleteFor` for *every* successful parse at every bit and
  every level, not just the level reached by a real header. There is only
  one `results bit`, and its record includes level. `Audit.Parallel.level_unique`
  proves two successful levels there must be equal. On the published
  `concatFpStream`, the toy oracle succeeds at bit 32 at levels 1 and 2.
  `accepted_but_never_complete` proves both that the published pool accepts
  and that **no** pool satisfies that premise. On a real one-byte block
  Rust decode_blocks returns 41 and end 208 at both levels. This limits
  `complete_pool_accepts_without_fallback`. It leaves the soundness of
  `walkChain_accepted_eq_seq`, `walkChain_fellBack_prefix` and
  `streamFallback_eq_seqDecodePrefix` intact. Those are useful results
  even with missing or extra candidates. Coverage of every magic by
  `blockMagicsParallel_eq_reference` does not imply applicable results.
* **Placement.** Placement.lean:266–309 observes end bit, level and
  checksum, without using `BlockPlan.len`. On the same correctly decoded
  one-byte toy block, `blind_length` checks lengths one and zero both
  pass. Rust valid also leaves length to plan, Pool::take and finish.
  `deferred_placement_any_order_eq_concat` and `runEpochs_eq_concat`
  prove useful list writes and growth results. The direct theorem in
  EndToEnd.lean:102–125 takes truthful per-item results, gate success,
  the permutation of exact prefix writes, capacity and the output relation
  as hypotheses for every accepted attempt. It still needs the connection
  from plans to the actual write trace. The page theorem sums lengths and
  proves page-local bounds. `page_alias` gives two identical (0,0,1)
  pieces for two bytes, one unit page. Reuse requires a consumer watermark.
* **Oracle and schedule.** `BlockOracle` only requires progress, bounds
  and matching magic. The abstract sequential and parallel functions can
  agree using a toy checksum or even an oracle that rejects every item.
  EndToEnd.lean:132 reduces supplied indexed outcomes in any completion
  order to `seqOutcomes` of those outcomes. No oracle occurs there.
  `drainReady_any_perm_eq_seq` and `drainReader_to_completion_eq` give
  ordering and read conservation. Still prove outcome generation, progress,
  and that the actual reader reaches the completion hypothesis. The route
  theorem in lines 36–58 uses ordinary `elimToPrefix` on `ofColumn`.
* **Ranges.** The header of OrderedOutput.lean advertises
  `scan_decode_blocks_eq_seqDecode`. There is no such declaration.
  At 1153 `decodeBlocksRange_single_span` assumes a successful oracle
  parse and exactly matching span. No scan partition is constructed.
  Errors in lines 1126–1149 drop the relative block index. On empty data
  at [0,1), Lean gives Truncated with no block, Rust Some(0) at bit 0.
  With late-bad at [32,384) Rust gives Some(1) at bit 208, leaving 41
  after an initial cc. Starting at bit 208 gives Some(0) and just cc.
  With end bit 207 for the good first block Rust reports RangeOvershoot.
  Asking for [208,209) at its footer gives a successful stream-end record
  with end 288. The Lean result also omits this end and footer metadata.

### Cells, lanes and cooperative inversion

[2799b783](https://github.com/lmmx/mibz2/tree/2799b783390d6c1f68a1dd2d522e93f289b82487/research/lean-bwt/LeanBwt/CellsLanes)
proves general doubling and cycle assembly, even for a final partial lap.
[Audit.stitched](CellsCheck.lean) composes
`repeatDoubling_cycleSegWords_eq_walkWords` with this audit's `band` and
`open_read`. It derives the retained permutation and nonempty words from
the auxiliary equations and scatter. For **any** anchor set containing
the retained mark, the ideal stitched and repeated result is the n-byte
walk. This also handles columns outside the BWT image.

* OpenLanes.lean:917 takes correct per-anchor segment contents as `hseg`.
  It builds the order of segments on the cycle mathematically. Its
  application still requires the log, link traversal, permutation and tail
  construction. At 989 `openLanesPipeline_bwt` uses an original prefix
  and requires the original primary below its width. At the shipped
  256-retained-row threshold, take B^16 A C^16 … P^16 Q^14 0^17
  (final character ASCII zero), primary 271. `Audit.lane_mark` computes
  n=272, m=256, mark=255. This is minimal for m≥256 with *any* skipped
  row at threshold 16, since suppressing a maximal run removes at least
  16. [routes.py](routes.py) verifies all 272 distinct rotations, exact
  last column and primary, full output via libbz2, Rust and both direct
  Open variants, end bit 701. The trace identifies Open, without a claim
  about a specific internal lane path.
* CellsSlp.lean:493 commutes one step with a WordIET, assuming even
  inactive nodes are well formed. `lazyStep_eq_eagerStep` materialises
  a state. `runCopyQueue_eq_target` needs ready bytes, matching sources
  in schedule order and coverage. At CoopAndDispatch.lean:436 the
  telescoping bucket result also needs the actual local scatter equation
  `hwrites`. The cooperative cycle theorem is substantial. The dispatcher
  at 728 still assumes `EngineFastPaths.Sound` for every fast success.
  `Audit.wrong_success` shows how a one-byte wrong success bypasses fallback.

### Frontend, routes and backend

The frontend [3b112f47](https://github.com/lmmx/mibz2/tree/3b112f47b49053dbc5f8f5ce4bb8f034e5c7f2e0/research/lean-bwt/LeanBwt/FrontEnd),
routes [3b48363b](https://github.com/lmmx/mibz2/tree/3b48363b95d29ebe8f919c649c2fbd8a594a7aff/research/lean-bwt/LeanBwt/Routes)
and backend [41cb75bd](https://github.com/lmmx/mibz2/tree/41cb75bd7d8f63d2d8b937ee30c6f0a884a27f7c/research/lean-bwt/LeanBwt/BackEnd)
all built without modification. The last includes the earlier CRC
[64f260b8](https://github.com/lmmx/mibz2/blob/64f260b81a161444820f1802925fd99bb52ee293/research/lean-bwt/LeanBwt/BackEnd/Crc32.lean).

**Successful block.** [FrontCheck.lean](FrontCheck.lean) imports all three.
`decodeBlockToBwtInput_spec` is real evidence starting at compressed
**item bits**. It proves a strictly ordered 1–256 byte alphabet, a valid
primary, column bound, exact cap-127 expansion and counts, maximality
modulo splits and an upper cursor bound. Its BWT round trip additionally
assumes the output is exactly the BWT pair for a supplied text. The
front and back error types are different. The frontend returns an
absolute end, the backend wants consumed bits. The two UInt8 linear
order instances in Routes and BackEnd agree by `Audit.Items.orders`.
`Audit.Items.routed` proves every abstract shipped route on a frontend
success followed by the backend finish gives exactly `decodeBlockFull`.
This includes fallback, nonimage columns, RLE failure and CRC mismatch.

**Model boundaries.** Routes/Dispatch.lean:294–327 packages a proof of
`SoundCandidate` with each `VerifiedAttempt`. The pass-one example uses
`canonicalWiredGraph`, with first return and words built into its definition.
`all_shipped_routes_eq_refCheckedInvert` at 396 is a theorem about such
values. It does not derive a proof for an arbitrary successful Rust
attempt. `runOpenEmitter_sound` requires a representing graph and emitter
validity. BackEnd/Stream.lean:336 still takes a body parser. Its
`decodeBlockRange_append` composes supplied positioned blocks, without
deriving those positions. `decodeBlockFull_encodeBlock` allows the
pre-BWT length up to maxBlockLen + 10, a primary check margin. An
accepted frontend column must satisfy the stricter maxBlockLen.

**Observable differences in malformed cases.** These are separations
between definitions, with no claim that a checked Lean proposition is false.

| Small input | Observed difference | Cause |
|---|---|---|
| First 15 bytes of random-flag, `425a683131415926535981b02d8b80` | Rust and FrontEnd give Randomised. BackEnd gives Truncated for *every* body parser. | Bit 112 is available. Rust block.rs:572–576 checks it immediately. BackEnd/Stream.lean:249–262 matches the 24-bit primary too before testing it. This is the first byte containing that flag. |
| First 20 bytes of the one-H stream, `425a6831314159265359a379dd84000000040000` | Rust gives Truncated. FrontEnd gives NoSymbols. | The group bitmap ends at 153. The selected group ends at 169, beyond bit 160. Missing bits read as zero. On NoSymbols, BlockFrontEnd.lean:389–392 reports 153 and loses the overrun. Twenty is the first byte count covering 153. |
| Header parser called with first=false at exact EOF | FrontEnd reports TrailingData. BackEnd returns a normal stop. | Check for EOF before invoking the former, as the parallel model does. This helper difference is not a disagreement of two whole decoders. |

For the first two rows the Rust block/bit is (0,32). Direct libbz2
returns −7 on both. `Audit.Items.F.lost_overrun` and
`Audit.Items.truncated_flag` check the actual model results.
The `overran` and cursor proofs for the bit reader by themselves cannot
determine which errors mask one another in the composed parser.

[Audit.Payload.no_body](PayloadCheck.lean) lifts the first witness
to both **whole-input** APIs. There is no body parser whatsoever
for which BackEnd.decodeBzip2Streams and Parallel.seqDecode using the
joined oracle agree on all inputs, even observing just the proposition
“failed with Truncated at block zero, bit 32”. Changing a parser argument
or unifying the error types cannot rectify that disagreement. The flag
check and the position of the truncation check matter.

**CRC.** Crc32.lean proves list-update equivalence with the bit recurrence,
including `crcUpdateSliced_eq_bitwise`, `clmulUpdate_eq_bitwise`, and
`combineCrcs_append`. These are mathematical algorithm equalities.
[CrcCheck.lean](CrcCheck.lean) proves the byte and list update agree with
the older Decoder, then `Audit.Backend.consume` and `stream` compose
RLE and checksum results. The five-byte equality from the baseline also
holds for the new CRC. `distant_swap` proves a distinct limitation.
Swapping the two ends of **any** 33-block checksum list preserves the
combined value, because the rotations differ by 32. With A, 31 copies
of C, B as separate one-byte blocks, both orders give 7a8ecfc3.
With 30 copies the footers are ffffffff and 741d4a4a. Rust, Python and
direct libbz2 agree on full bytes for all four streams. Stream order
has to be proved through the block chain and placement.

### From admission to links

[RouteCheck.lean](RouteCheck.lean) checks the interface of 3b112f47,
3b48363b and 2799b783. `Audit.records_eq` transports the actual frontend
records into Routes, `Audit.gates` proves the two preliminary Open decisions
agree for all arguments. This does **not** guarantee admission.

* With one record A⁷, primary 0, the lazy gate passes. The retained width
  is seven and the dense cap is one. `Audit.preliminary_only` checks both.
  Seven is the first positive n admitting one record at 20r < 3n.
  Eleven is the first with 10r < n. In [routes.tsv](routes.tsv) both
  full decodes pass. Normal Open declines the first and takes the second,
  forced Open takes both. The first yields 71 copies of A after RLE1.
  See src/open.rs:2803–2814 (may skip the precheck) and 729 (actual cap).
* `Audit.represents` constructs the proof-carrying
  `WiredOpenGraph.Represents` from the auxiliary exchange laws, two
  boundaries, rank and slot bijections, marked rank and scatter equation.
  It uses `Audit.band` and works for a supplied graph with unrelated
  cycles. This removes the need to postulate first return directly.
  [Audit.Slots.read](Slots.lean) derives both bijections and the logical
  queue-pop law from the split. [Audit.Slots.assembled](Scatter.lean)
  supplies a permutation and words meeting every such prescription.
  [The labelled construction](GRAPH.md#the-labelled-exchange) now
  supplies the exchange. The indexed writes with physical queues remain
  an implementation obligation.

### Spiral and settlement

[bcfe776e](https://github.com/lmmx/mibz2/tree/bcfe776e036a87fcffa8ce3f4ff48ddb54fd36a9/research/lean-bwt/LeanBwt/Settlement)
built unchanged. Its `spiralStep_eq_iterate_step` is a strong local result.
It gives a batch of exactly q ordinary steps. The stopping tests are
different. [SpiralCheck.lean](SpiralCheck.lean) exhibits top [0,1], bottom
[1,0], widths [1,3], target 3. The target is a bottom boundary only.
One ordinary step stops at 3, the batch takes two and stops at 2.
Two labels and widths 1 and 3 are minimal for q ≥ 2 because the widths
are positive and the quotient is (larger − 1) / smaller.

`Audit.Batch.same` proves **equality of final states** when the target is
a boundary in both orders, even for empty terminal words. A contraction
can shrink only a last interval. The unaffected prefix in the order
ending in that interval gives the lower bound m. The local iterate
theorem, monotonicity of width and `Audit.keep` then give the same stop.
This addresses exact stopping without assuming an orbit meets the cut.

The two `spiralElim_*_endToEnd` statements in Settlement.lean start with
a true BWT, an orbit meeting the surviving prefix and a supplied list
whose flattening is already the tour. The interval proof also takes
`IntervalRleGuards`. The SWAR interior test
`scanLongWordFlags_interior_iff` and `guardA_rules_out_unfinished` are
useful. The latter requires exclusion over **all** cyclic quartet hits.
One must still obtain their coverage from the scanner and boundary
handling, then prove the exact count predicate and both exclusions in
IntervalRle.lean:193–200.

[IntervalCheck.lean](IntervalCheck.lean) proves that the two scalar RLE1
definitions agree, that the CRC functions agree and that **every** chunk
partition settles to the backend bytes and CRC or retries on an unfinished
run. It needs no source text. The witnesses below separate the hypotheses.
The numbers use ASCII A = 65, B = 66 and a final byte of value zero.

| Raw input | Consequence |
|---|---|
| A⁵ 00 | Greedy gives A⁶⁹ 00. Editing count slots 4 and 5 drops the zero. A count equal to the letter creates the second hit. |
| A⁴ B⁴ 00 | Greedy gives A⁷⁰ B³ 00. Editing 4 and 8 drops the zero. A quartet starts at the count itself. |
| A⁴ 07 | An 11-byte success, already larger than 2n when n = 5. This model of chunk settlement cannot retry here. |

The first two are shortest for those overlaps with two in-bounds count
slots (starts separated by one and four). Both were turned into real
streams. Rust and libbz2 agree on the full 70 and 74 bytes respectively.
The third tests the **predicate**, without claiming a tiny block reaches
the specialised path. src/open/out_tail_tour.rs:218–236 can decline on
positive excursion alone, over and above unfinished runs. On a retry
src/open.rs:856–869 rebuilds from preserved queues. `resolveSettleOutcome`
instead receives the raw bytes directly. Proving those bytes survive
or can be recovered is essential to a refinement.

### An executable join and a smaller completeness hypothesis

The following are **additional independent interface proofs**, built from
the six isolated snapshots above. No parser or inversion routine is copied.

1. [CursorCheck.lean](CursorCheck.lean) proves the bit readers agree
   and `Audit.Cursor.progress` establishes the obligations that were
   missing from the successful frontend specification. At arbitrary
   starting bit p a footer ends exactly at p+80. A block ends at least
   at p+139 (a deliberately loose bound from the fixed fields). Both
   ends are in bounds and the 48-bit markers agree with the scanner.
   The proof tracks successful bitmap, selector, length, table, symbol
   and group transitions. It makes no assertion about failed reads.
2. [OracleCheck.lean](OracleCheck.lean) uses those facts to construct a
   `Parallel.BlockOracle`. It passes the published frontend's absolute
   cursor directly, uses `Routes.walkPlain` and `BackEnd.finishBlock`
   and preserves their errors. `Audit.Join.finish_eq` connects this
   executable block to the noncomputable `decodeBlockFull` on frontend
   success. `finish_errors` excludes all backend errors except an
   unfinished group or a block checksum mismatch at this stage. This
   matters since even the nominal error types differ in their I/O fields.
   `recovery` gives prefix and first-error equality on every byte list
   for every pool satisfying `pool_sound`. This is an internal equality
   to `seqDecodePrefix` using the same parser, so any parser error is
   shared by both sides.
3. [ReachCheck.lean](ReachCheck.lean) proves `Audit.Chain.accepts`.
   Starting at bit zero, follow stream headers, successful blocks and
   verified aligned footers. Require a candidate with a successful result
   at the reached level only when such a block is parsed. The pool soundness
   invariant forces the saved end, CRC and bytes. This suffices for zero
   fallback on valid inputs. Candidate scanning supplies membership for
   these positions. Worker success at the right level is still required.
4. [RealCheck.lean](RealCheck.lean) kernel-checks the actual 36-byte
   `single` fixture. Item 32 succeeds at both levels 1 and 2, ends at 208,
   and gives A with CRC 81b02d8b. The only reachable level is 1. No pool
   can satisfy `IsCompleteFor`. A one-entry pool satisfies `Covers` and
   accepts exactly [[65]]. These statements coexist with every published
   theorem.

**Differential replay.** [compare.py](compare.py) drives
[OracleProbe.lean](OracleProbe.lean) and [observe.rs](observe.rs) on 1,577
observations (1,446 distinct inputs). It compares every byte emitted before
EOF or failure and the whole terminal status, including error location and
CRC fields. The Rust probe reads three bytes at a time with BzReader::new,
parallel and parallel_in_memory (two threads) and checks decode as well.
All 45 named cases, 584 individual bit flips across `single` and
`partial-cycle` and 642 small binary column/primary inputs agreed.
Of 306 prefix observations, eight (six distinct inputs) differed solely
in error kind. [comparison.tsv](comparison.tsv) records all differences.
The lib-first column observes only the first stream. A there means a good
first stream before the second truncated one.

Besides H.20 above, the 24-byte prefix of `single` is
`425a683131415926535981b02d8b00000004002000200021`.
Only 192 bits exist. The first length table starts at bit 188 and consumes
through 196 using implicit zeros. A second length starts at 196 and fails
with BadCodeLength. BlockFrontEnd.lean:408–411 reports the pre-table
position 188. `Audit.Real.length_error` checks all these results.
Rust returns Truncated. This also recurs after the first delivered A at
bit 208 or 320. The terminal status differs even though the delivered
prefix and the error location agree.

The resulting executable path starts at bytes. It is a composed model
with concrete, falsified error-equivalence claims, separate from the
baseline inversion proofs. Restoring a reliable overrun/precedence result
is a mathematical specification issue before any Rust refinement proof.

### Two successful items, one stream boundary

[compact.py](compact.py) constructs this stream independently of the
reference parser. All ranges are half-open bit intervals.

```text
425a68313141592653599071c479000002c0007e00200040c006010c50564994d675ab54168000000800000208000840409c5dc914e1424241c711e4
```

* At bit 32 the outer block ends at 398, producing 592 bytes with CRC
  9071c479. The alphabet is 00 through 05. There is no RLE1 quartet. The
  sorted rotations are all different, row 5 is the original text, and
  `bzip2 -1c` of the text gives the same last column and pre-RLE1 output.
  The compressed encoding can differ.
* At bit 218 a complete block ends at 394, producing 1b with CRC d6ad505a.
  [Audit.Nested.inside](NestedCheck.lean) checks this on the executable
  oracle by kernel reduction. `candidate` deduces scanner membership
  for every worker count. `crossed` checks the outer frontend consumes
  61 symbols including EOB and crosses the entire inner item. The outer
  checksum and complete output are checked by execution.
* Rust `scan` lists just [32,398). Independent calls to `decode_blocks`
  accept both spans. The serial, parallel and four kernel wrappers,
  the composed Lean oracle, Python bz2 and the direct libbz2 call agree
  on all outer bytes. Direct placement refuses even with capacity 1,024.
  The budget wrapper retries and returns the correct bytes.

The one-byte inner item occupies 176 bits. Prepend 100 and append 0, then
interpret the result as 60 width-three outer codes. Invert MTF and run
coding on those codes to find the outer column. The outer header uses
215 bits, then 180 payload bits, a three-bit EOB and an 80-bit footer.
Two pad bits bring the total to 60 bytes.

**Minimality within cases.block.** Require two equal-width tables and a
176-bit item wholly inside the non-EOB codes. At width two, either alignment
of the marker forces 11, an EOB or unassigned code. At width three, every
alignment forces at least symbol 5, so at least five used bytes are needed.
Count 187 bits through the selector count, at least two selector bits, at
least 2 × (5 + 5 + 2) table bits, at least 3 × (59 + 1) symbol bits and
80 footer bits. This gives 473 bits, exceeding 59 bytes. `lower_bound`
checks every alignment and widths 2 through 9, including that larger
widths cannot fit in 59 bytes. Variable-width coding is outside this bound.

The same replay tests [217,393) → 1a in a 60-byte nonimage case with 455
zero output bytes and [228,404) → 41 in a 61-byte genuine transform with
336 output bytes. All three are additional to [comparison.tsv](comparison.tsv).
After a default-target build the Rust and libbz2 checks can be run alone.

```sh
d=research/explorations/decoder-completeness-audit
python3 -B "$d/compact.py" target/debug/audit-routes target/debug/audit-probe
```

### An accepted overfull code table

[CodeCheck.lean](CodeCheck.lean) and [routes.py](routes.py) agree on the
exact input below. The 36 bytes form a complete stream.

```text
425a68313141592653595c505bd20000000400200020002130411772453850905c505bd2
```

There is one used byte A. Table 0 has lengths [2,1,1], table 1 has
[2,2,2]. The only selector picks table 0. Code 0 means RUNB, code 1
means EOB. Code 4 for RUNA cannot fit two bits. The payload 01 gives
two As, the end position 208 and CRC 5c505bd2. Rust, Python bz2, direct
libbz2 and the joined Lean parser accept. `Audit.Codes.accepted` and
`overfull` kernel-check the selected lengths, symbols, output and excess
Kraft mass, 5/4. The unselected table plays no part in this failure
of the proposed implication from success to Kraft admissibility.

This is a shortest successful stream containing a nonempty block under
the stated grammar. It needs at least 32 header bits, 105 fixed block
bits, 32 map bits, 18 group/selector count bits, one unary selector bit,
two tables each of at least 5+3 bits, two one-bit symbols (data and EOB)
and 80 footer bits. The sum is 286, requiring at least 36 bytes.

**A sufficient interface.** The published `canonicalCode_lt_pow` and
`decodeSlow_canonical_roundtrip` require `KraftValid`. The latter is a
one-way statement. `Audit.Codes.decode_iff` assumes just 1–20 for every
length. It proves that `decodeSlow` from p succeeds with (s,v) iff s is
in the alphabet, v = p + length[s] and the next length[s] bits equal
the integer canonical code for s. In particular no unreachable symbol
can be returned. There is no premise of nonempty input or Kraft validity.

The key is a lower bound on the current prefix, initially zero. A failed
length comparison establishes the next lower bound by doubling. At a hit,
the canonical permutation index belongs to the unique cumulative-count
interval for that length. Conversely, a matching code precludes a shorter
hit by `firstCode_mono_shift`. `Audit.Codes.tables` lifts this to the
published single-symbol root lookup for every table built by a successful
`readAllTables` starting with an empty accumulator. This uses
`readLengthsRef_bounds` and `decodeRootLut1_eq_decodeSlow`. The bit reader
still pads with zeros. Require v ≤ 8 × input length before claiming
physical consumption. Neither exact failure precedence nor the Rust lookup
layout follows from this law.

### Successful payloads, including partial last groups

[PayloadCheck.lean](PayloadCheck.lean) takes the step from one code
to all groups of a block. `Token` is an integer canonical-code equality,
the symbol range, the exact bit increment and a physical end bound.
`Group` either consumes the allotted slots without EOB, or terminates
at the first EOB within them. `Body` follows one selector per 50 slots,
allowing an unused selector suffix only in the terminal clause.
Neither grammar calls a Huffman decoder. The physical bound matters
because the underlying readBits is total with zero padding.

`item_iff` proves both directions for every input and block result,
including the published header, all symbols and exact end bit. It
handles tables like the preceding example. `header` derives agreement
of every table's EOB with the block header. `no_suffix` gives
syms = ys ++ [EOB], EOB absent in ys, and |ys| < 50 × selector count.
This rules out the synthetic missing and surplus symbol cases in the
successful parser image. It leaves raw header correctness, which error
is returned on a **failed** parse and implementation refinement open.

### Same whole decoder, different range errors

[RangeCheck.lean](RangeCheck.lean) checks the split between parsing the
Huffman item and evaluating the block. Move each failed decoded block
to a top-level item error of the same kind. This still gives a lawful
`BlockOracle`. `Audit.Ranges.same` proves by induction that this change
preserves **every** sequential prefix and located terminal error, for
arbitrary input bytes and arbitrary oracles. It also preserves the whole
decoder, which only observes this pair.

For a desired end q strictly between the item start and its EOB,
`distinguish` gives RangeOvershoot on the original failed block and the
block error on the changed oracle. `separation` exhibits two concrete
oracles agreeing on every sequential observation yet disagreeing on
a range. Conversely, `consecutive` proves the successful multi-block
range law when actual item calls supply a contiguous chain at one level.
This extends the published single-span theorem without assuming a list
of lengths alone identifies block positions.

These 26-byte inputs contain a whole Huffman block at [32,208) and no
footer. The [Rust probe](ranges.rs) also uses the complete 36-byte
fixtures with consistent footers and the shorter 25-byte prefixes.
The two literals are checked against [cases.py](cases.py) in the replay.

| Item | Hex through EOB | Rust range [32,33) | Joined Lean range [32,33) | Rust through 208 |
|---|---|---|---|---|
| bad-orig | `425a683131415926535981b02d8b000000840020002000210102` | RangeOvershoot | BadOrigPtr | BadOrigPtr |
| bad-block | `425a68313141592653598cf30b52000000040020002000210102` | RangeOvershoot | RangeOvershoot | BlockCrc |

The short request covers one bit, the smallest positive requested width.
Even one Huffman EOB with the minimal header takes at least 205 bits
including BZh, hence at least 26 bytes. Both 25-byte prefixes cause
Truncated in Rust. Rust also overshoots at requested end 207. The output
canary stays unchanged. Each error is at block 0, bit 32. The published
range code omits the index. `Audit.Ranges.primary` checks that the raw
frontend has an end position in the first case. My joined oracle calls
`decodeBlockToBwtInput` before presenting that position and therefore
loses it on BadOrigPtr. This is a gap in using the join for ranges, with
no implication of a bug in the Rust whole decoder.

On both complete fixtures Rust `scan` produces [32,208) and then EOF.
A stored fold is sufficient for that check. On bad-footer, it produces
the same span followed by StreamCrc. Yet `decode_blocks` on [32,209)
appends A and returns the footer's zero, end 288 and stream_end true.
This demonstrates the obligation on a caller combining range results.

### Small Huffman table enumeration

[tables.py](tables.py) covers every length triple in {1,2,3}³ for the
selected table of a one-byte alphabet. The second table always has
lengths [2,2,2]. For each triple, append four arbitrary bits and pad
to a byte without a footer. This gives 432 distinct inputs. Separately
compute canonical codes by summing occupied intervals. For each of RUNA
and RUNB followed by EOB, emit a complete stream if both codes fit.
This adds 44 inputs. Three of these 476 are also in the original corpus.

[All observations](tables.tsv) match between the joined Lean reference
and Rust. The probe compares complete status and delivered prefix before
grouping. All 44 complete streams also match both libbz2 calls. Four use
overfull tables, two delivering A and two AA. In 27 of the short tails
the reader delivers A before Truncated. In 106 of them Rust and Lean
report BadHuffmanCode while libbz2 returns −7 (unexpected EOF). One
26-byte example is `425a683131415926535981b02d8b000000040020002000210103`.
After RUNA the unassigned prefix 11 cannot complete any code of [2,2,2].
Appending three zero bytes changes libbz2's response to −4 (data error).
This is a further reason to specify the malformed-input policy.

### When does a read schedule finish?

In Parallel/EndToEnd.lean:176 the initial state uses `[sf.1]`, a single
list containing the entire prefix. In OrderedOutput.lean:955 a call returns
at most what is left in the current block. Once two blocks have been joined,
even the completion predicate can change.

| Input and capacities | One combined block | Separate blocks and Rust |
|---|---|---|
| `two`, [2] | AB, no bytes pending | A, B pending |
| `swapped-fold`, [2,2] | AB then StreamCrc | A then B, footer error pending |
| empty input, [0] | Ok(0), Empty pending | Ok(0) for sequential and parallel, immediate Empty for the forced pool |

[ReaderCheck.lean](ReaderCheck.lean) proves the first two distinctions
(`split` and `delayed`) and the model's zero-capacity response (`pending`).
A single capacity-two request on two one-byte blocks is the smallest
positive example of the partition issue. The terminal error is observed
on the next positive call after B. On `late-bad` the same zero-capacity
distinction occurs after A with BlockCrc at 208.

[ranges.rs](ranges.rs) checks the exact call results on the public
sequential and parallel readers and forces the pool via
`parallel_in_memory_as(data,2,Some(1))`. The pool calls fill_buf even
when the buffer is empty (src/read.rs:447). The sequential reader and
parallel decoder check for zero space before advancing (src/read.rs:587,
src/parallel.rs:1030). After the first error all three returned the same
error again at both capacities. This is a difference in call timing. It
does not refute the aggregate theorem or show lost bytes.

**A sufficient condition without the completion hypothesis.**
`Audit.Delivery.drain` proves that for *any* partition, including empty
blocks, L positive-capacity reads suffice for L successful bytes. Add
one positive read when a terminal error is due. Arbitrary zero-capacity
calls may be interleaved. A successful empty positive read implies clean
EOF (`empty_ok`). Otherwise each success consumes at least one byte
while the error remains pending, so the existing conservation theorem
applies by the end of this schedule. This is a condition on executions
of the published read model. Actual progress, block production and
handover still require refinement. Returning all bytes of a successful
stream does not in itself force the caller to observe an EOF read.

### Substituting Open in the reference decoder

[MarkedCheck.lean](MarkedCheck.lean) checks four interfaces against the
separately published tranches.

* `batched` discharges both boundary premises of Audit.Batch.same. The
  published spiral loop gives exactly the same exchange at retained width.
* `represented` supplies Routes.WiredOpenGraph.Represents for the logical
  graph actually obtained from the labelled split and queue. `repeated`
  then proves the marked cycle can be repeated to n bytes.
* `anchored` applies the CellsLanes anchor theorem to this permutation.
  Any anchor set including the retained mark works if the model follows
  one full marked anchor cycle. Other cycles are irrelevant. The theorem
  does not establish the link log or itinerary produced in Rust.
* `replace` gives equality of the whole BlockOracle using the ordinary
  n-visit spelling and the same FrontEnd, settlement and error conversion.
  The proof includes unsigned byte order, conversion to and from ℕ and
  invalid primary indices. `streams` now has only the input, threshold
  and a pool satisfying its soundness contract. The sequential equality
  also follows from `replace` without a pool. The new functions use
  mathematical permutations. The executable joined oracle remains the
  Plain representative. Each [comparison](comparison.tsv), including
  the two kinds of truncation discrepancies, transfers by equality.

### Deriving speculative addresses and retry

[PlanCheck.lean](PlanCheck.lean) connects three separately published
abstractions, the pool, contiguous validation and writes. It proves a
sufficient construction, without assuming success of a placement attempt
or that the produced write list already has the correct addresses.

* Given any sound pool, take the plans **and** payloads from the same
  indexed replies. A missing reply contributes no bytes and no plan.
  Each present plan uses the expanded length. The proof of `chain`
  supplies the per-candidate finish premise to `contiguousValid_sound`
  from `pool_sound`. This needs no global candidate-coverage premise.
* Issue a job using the exclusive sum of the preceding plan lengths.
  `layout` derives both equality to `prefixWrites` and the actual
  flattened length. For any permutation of these jobs, `placed` gives
  the exact prefix and untouched suffix upon validation and a capacity
  check. No claim is made about useful bytes on refusal.
* `recover` returns that prefix only on both checks. Otherwise it
  disregards the whole private buffer and uses `pooledRecover`, which
  can itself fall back to the sequential decoder. `direct` obtains
  the sound pool by applying the labelled Open oracle at the supplied
  guesses. For **all byte strings, candidate lists, level guesses,
  thresholds, initial buffers and job permutations** the result equals
  `seqDecode Join.oracle`. This includes the oracle's known differences
  in error priority. In particular the proof requires no successful
  worker on a malformed input.

Lean checks the following cases on [Real.single](RealCheck.lean). Rust
range decoding at levels 1 and 2 also returns A and end bit 208.
The duplicate is a deliberate adversarial input to the mathematical
interface, with no assertion that the Rust scanner duplicates hits.

| Position list and guessed level | Private result and publication |
|---|---|
| [32], 1 | The genuine one-byte reply leads to direct success. Substitution of length zero still passes the chain gate alone. |
| [32,32], 1 | Reversed jobs write 4141 hex. The extra entry invalidates the direct attempt. Only 41 is returned. |
| [32], 2 | The private byte is correct. The header rejects the guessed level and both speculative paths decline. Sequential replay returns 41. |

The implementation question is whether the actual planning and delayed
finish stages agree as these common replies do. The ideal worker here
knows the final bytes. Rust can plan before it materialises them.
The proof does not assume honest lengths suffice if jobs can be lost,
repeated after assignment, written to other addresses, or published
despite refusal.
