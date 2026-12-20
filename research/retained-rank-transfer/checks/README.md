# Safety and differential record

Experimental source [b607368cb83d9449b9428da01ed86b6e6b2c4481](https://github.com/lmmx/mibz2/tree/b607368cb83d9449b9428da01ed86b6e6b2c4481),
relative to `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de`. The feature is
`retained-ranks`. No new unchecked operation. This argument covers the
new input to the existing unsafe paths. It does not replace their original
proofs or independent review.

## From symbols to counts

The AVX2 split front still completes its bounded writes, checks nonzero
`pos <= max_len <= 900000` and publishes both vector lengths before
`finish_rank`. No raw output pointer is used after the handoff. The safe
primary correction may reallocate either vector. It operates on disjoint,
ordered positive spans. Counts, positions and their prefixes never exceed
the block length, so fit in u32, and encoded widths fit 24 bits.

* For a primary outside thick strips subtract just the widths ending at
  or before it. If outside the block, its origin check still rejects it
  before using it as a row. For a primary inside one strip, insert a
  singleton at the exact boundary of preceding thin runs. The index exists
  because the intervening non-thin widths were subtracted. Keep only
  nonempty fragments. Increase the right fragment's same-byte rank and
  those of later strips of that byte by one. Charge the unsplit run for
  the admission count. Thin runs keep widths in 1..16.
* The sum of all thin widths is m and each byte count is exactly its
  share. The ordinary queue reserves 16 extra slots for every nonempty
  bucket, tests its total size against output space and bounds the number
  of epochs. A 16-lane store beginning before a bucket's end cannot pass
  its guard. A crossing uses the existing split handling. No future access
  consumes an overwritten guard.
* A refusal can rebuild the exact CAP=127 stream by merging the ordered
  thin runs with the raw fragments by position, coalescing equal neighbours
  **before** capping. Counts are thin counts plus the corresponding
  fragment widths. On this route neither the old absolute strip table nor
  the old thick-row totals are read. Test both the reconstructed counts
  and the complete capped sequence.

## Lists, nodes and tape

Let s be the number of corrected strips. A side has at most s+1 gaps. Thus
one sentinel, s strips and both sides' gaps fit in 3s+3 nodes. Before
constructing use only Narrow with 3s+3 ≤ 65536, at least four u32 words
per possible node, and a header of 4s words disjoint from the arena. The
direct path uses the first 2s header words. No raw pointer escapes a change
of the backing vectors. Wide, active interval metadata and exhausted tape
can decline to the exact retry.

1. Within each byte the strip cursor starts at the sum of preceding strip
   counts. It advances once per strip of that byte. Every pair is written
   exactly once. Sum the preceding **thin** counts and current same-byte
   thin rank to find its retained image coordinate. This is monotone under
   stable byte order. A difference of successive ranks is exactly the
   gap in the absolute-coordinate construction. The intervening thick
   prefix cancels. See the [order and scatter proofs](https://github.com/lmmx/mibz2/blob/9ebec124a36cfb0286d43742515f06863ea182af/research/lean-bwt/LeanBwt/RankGaps.lean).
2. Only in-bounds safe slice operations build the lists. Each node is
   fully initialized with one positive width, one empty word or the same
   one-byte atom as before, and both link words. Sentinel zero carries
   width and word zero. Atom offsets 0..255 fit the checked tape limit.
   The reserved region, 16-byte padding and cold-put checks are unchanged.
3. On top the image gaps precede the contiguous domain sequence. Close
   the rotation by replacing both provisional successors and both
   predecessors, including the one-element case. Even a provisional
   id+1 of 65536 is discarded before publishing. On bottom the domain gaps
   precede the stable strip sequence with its image gaps. Complete each
   pair on arrival of its successor and explicitly terminate the last node
   with successor zero. Every nonzero link is at most the last allocated
   id and every id occurs exactly once in each order. Neither side lacks a
   retained gap when m is positive. The two sentinels share node zero.
4. The same two labelled orders, widths, tape offsets and widest width
   give the same spiral choice, V6b steps and stable bands up to node
   renaming. The allocation, resource checks and fallback for the existing
   elimination and spelling paths remain in force. Tests compare the
   pre-elimination arena with an independent absolute model, check the
   bounded invariant on all nodes, then compare live orders and tape after
   elimination. Removed nodes can retain different dead halfwords.

## Evidence and limits

* Rust 1.99.1 (58cf8f9c3), final source. Format check, clippy on library
  and tests with warnings denied, and the all-feature test build with
  warnings denied passed. Library tests with the trial features passed
  324, failed 0, ignored 7. Run under `taskset -c 0-3` to expose the
  four-CPU quota consistently to the topology tests. The separately
  enabled `wikidata_x4_programs_accepted` test matched bypassed output
  for 838,800,784 bytes with 932 accepted programs.
* Checked generated lists and eliminations on 4,096
  cases, primary positions at boundaries and inside strips, the last
  Narrow size and the Wide refusal, and short tape. See the tests in
  the two `retained.rs` modules on the source branch.
* Two Miri tests passed in a separate earlier diagnostic before the
  Rust 1.99.1-only instruction. They exercised primary/retry and the
  arena through the existing Narrow consumer. Miri did not exercise
  the native AVX2 loop. Later a test fixture switched from `repeat_n`
  to `resize` for compatibility with Rust 1.80. Decoder source unchanged.
  No Miri result is reported as a Rust 1.99.1 run.
* The ordinary tests killed all four mutations in [mutate.py](mutate.py)
  before relying on the corrupted lists. The mutations target singleton
  counts, later same-byte corrections, the rotation and image gap bases.
* Compare the two compiled decoder arms directly. [check.py](check.py)
  covers eight files at 1, 4 and 10 threads against libbz2. It also
  checks errors, bit locations and complete delivered prefixes on 324
  damaged streams, including 256 deterministic 1–3 bit fuzz cases.
  [blocks.sh](blocks.sh) reconstructs 431 complete individual members,
  finds 233 admitted blocks and checks five corruptions per block against
  the control. Late block CRC and four primary changes all give identical
  errors and emit no bytes. Whole-file tests and source are separate
  from the timed comparison.

| Transcript | Quantity | SHA-256, equal in both arms |
| --- | ---: | --- |
| whole | 24 | `719c73229665d7edea7e68073cbd704a2e8a8a132efcc7a6544044664ddbd501` |
| damage | 324 | `fa0fa3d2f048044571eeebb62ae3511aef7a89fb52a5ebf46b7457fad00610a3` |
| delivered prefix | 11,605,780 bytes | `f7466ba520f2b088f84c61a39915b6defd7c559791ee4713f584789c553a80fc` |
| admitted members + damaged variants | 1,398 | `c9748800ca431f27f0726736364e82c83599e1d4daf71701668d2776af108176` |

The compiled dry run accepted both eight-round grids. A separate one-round
local harness smoke check successfully returned the reference identity
`8ce2b0adf3117fb8-0000000000042fc4`, output length 838,800,784, positive
process CPU, wall and high-water memory in all four arms. These local
times do not enter the prediction. The harness tests passed 21/21,
cooperative driver 19/19 and queue tests 12/12.
