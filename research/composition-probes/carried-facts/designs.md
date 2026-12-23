# What each producer could give its consumer

Pre-census designs. H, M, P, I, W, V, S and R denote the order of the
eight stage pages. The nearest negative precedents use the line numbers in
[the exclusion audit](sources/stops.tsv). Eligibility is deliberately
narrow. Any rejected block takes the control, with its guard charged.

## Upstream

* **H1 — last-slot transition table.** For each ordered transition between
  active selectors in one block, compile a 10-bit table for the last
  codeword of the outgoing group plus the first one or two of the incoming
  group. A boundary handler consumes one outgoing symbol and hands the
  exact overshoot to the next group. Never read past EOB or an invalid
  entry. Unlike the single-loop V7–9 (226–228), no live boundary counter
  inside the four-step kernel. Charge every built table even on a single hit.
* **H2 — certified near pair.** In a K=2 or K=3 fast-root result beginning
  with two ranks in 1..8, change the first *stored* symbol to 240..247
  on blocks whose EOB is at most 240. The second symbol stays in place.
  A tagged first literal necessarily has width one. MTF consumes both
  moves using one precomposed 16-byte shuffle of the front bank, extracts
  both bytes in reverse register order and uses the ordinary width of the
  second. A truncated tail emitting one symbol uses the untagged value.
  Compare the 1 KiB pair bank to PAIR32's 31.7 KiB (175). Count actual
  co-issued pairs, not every adjacent near rank.
* **H3 — sign-coded literal tape.** When EOB ≤ 130, make the root and
  slow output write literals as 128 + rank − 1, preserving RUNA/B as 0/1.
  The bitmap producer gets one mask by a direct movemask. Rebase the
  STEPS index and keep the zero comparison. This consumes a bit of the
  symbol alphabet, unlike an extra position plane (58, 196).
* **H4 — cold root handoff across blocks.** The scanner keeps only the
  immediately preceding block's final selector table in a worker. Compare
  its entire canonical length vector and alphabet with the next block's
  first selector before table expansion. Reuse the packed root and subtable
  together on equality. Test the file-order opportunity and a ten-block
  stride. No cross-file cache. This exchanges one Huffman table, unlike
  the constructed-word dictionary of line 129.
* **M1 — width certificate per 64 symbols.** Produce a bit for a 64-symbol
  word containing a possible thick literal. Four following digits are
  necessary, and exactly four RUNA digits give width 16. A word without
  a possible thick literal uses a direct thin-only emit loop. Retain
  ordinary handling for the initial run and a last literal whose digits
  can cross the window. No general RLE2 execution inside the LUT (142–143,
  175). Include the window certificate, its branch and the slow boundary.
* **M2 — involution packets.** The bitmap producer marks strings of four
  consecutive symbol-2 moves. Each swaps register positions 0 and 1.
  Four cancel, so emit three one-byte records and the fourth with its
  real width, updating two histograms cumulatively when all are thin.
  Charge discovery and the general last-width case. This is a fixed
  identity of the move, independent of the lookup grouping in H2.

## Pass 1 and induction

* **P1 — local destination on every thin record.** Emit a u32 containing
  `byte:8, width−1:4, local_thin_rank:20`, capturing the old count from
  the split-front histogram operation already in flight. Pass 1 adds
  the byte base instead of maintaining 256 dependent cursors. Record
  epoch snapshots in the producer, including splits at the boundary.
  Correct an inserted primary before issuing tickets or fall back. Charge
  the wider stream. Line 195 moved the count itself out of the loop.
* **P2 — singleton tape with exception offsets.** The split front emits
  one byte per thin run and a list of (record number, width) for nonunits.
  The queue consumer uses a counted scalar iota loop up to the next
  exception, then its existing vector ramp for that record. Drain the
  identical u16 queue. This keeps run decoding out of wiring (32).
* **P3 — per-byte carry events.** Issue a low-byte queue plus a separate
  list of (bucket offset, high part) only when retained rank changes
  256-row page inside that bucket. Wiring walks these changes together
  with band ends. Empty page ranges cost one jump. Charge carry discovery,
  records and extra wire splits, including the first page when nonzero.
  No global 256-by-page snapshot array or wide row escape table (179).
* **I1 — terminal destinations instead of bottom links.** The producer
  assigns each bottom-prefix terminal an absolute retained start. Mark
  its link word with a destination tag. The active suffix still has real
  links. When the top wins over a bottom-prefix piece, its new right
  child takes the parent's start plus the residual width. Propagate a
  tag only there. No live bottom traversal after elimination. Pay the
  tests in strict splits along with the extra coordinate arithmetic.
  The prefix never becomes a tail while work remains. Unlike A1 this
  changes the splicing operation and removes `assign_bottom`.
* **I2 — immutable left prefix on the flat tape.** The producer stamps
  the last tape extent. When the next nonempty join takes that extent
  on the left, retain its old bytes and append only the right operand.
  All aliases still see the old prefix at the old length. Require no
  extended-length header on the result. Also quote the exact adjacent
  subrange case. This avoids copying an operand without adding the
  pointer DAG of line 15 or the speculative writes of line 218.
* **I3 — issue final bands from terminal contacts.** Keep the top
  byte cuts as a searchable vector. Give both families of terminals
  immutable start coordinates. When the other sides of both current tails carry
  terminal coordinates, send the completed intersection straight to a
  seal list with its final coordinates and byte. Subsequent suffix work
  need never traverse that intersection again. Charge the byte-cut search,
  coordinate propagation and reordering for a sequential queue drain.
  Compare the saved terminal scans to 158–161 and 172.

## Wiring and visiting order

* **W1 — epoch-resolved width queues.** At seal, consume the flat queue's
  epoch fences along the monotone per-byte source order. Emit independent
  tickets (source slot, destination, packed high bits, width) to three
  bounded streams for 1..3, 4..7 and at least 8 rows. The consumer issues
  one fixed fill family per stream, without per-band width dispatch or
  per-band epoch tests. Charge classification at seal and all split tickets.
  The control here calls `fill_fwd_u16_avx2`, separate from #3772's old
  OutQ branchless fill.
* **W2 — destination order from the bottom walk.** During bottom assignment
  give each surviving node a destination ordinal. Seal scatters its
  (possibly split) queue slices to that order, paying for additional byte
  cuts. Drain monotonically over destinations, writing full vectors even
  for tails. Later starts overwrite the speculative suffix. A guarded
  input and destination tail are mandatory. Price ticket generation,
  source reordering and padding. B's scatter was for eliminated rows only.
* **V1 — a one-way successor mailbox.** Wire the lower half of destinations
  before the upper half. Reserve an adjacent slot for each low source.
  A low→high edge sets the high row's single mailbox to that adjacent
  address. Later issue its outgoing edge there instead. Bijectivity means
  no other incoming edge needs repair. High→high landings cannot have
  mail. Charge the half-map expansion and all probes and stores. Compare
  line 20 and the one-edge layouts of 8 December.
* **V2 — colour a line at issue.** Inside each complete 65,536-row epoch
  xor bits 14–15 of the row into bits 12–13. This is an involution,
  preserving intra-line position. Pass 1 emits the transformed successor
  via the low-16 vector ramp. Wiring cuts destination bands at 4,096-row
  boundaries and uses the same map. Translate the primary and anchors.
  Count L2 set conflicts on identical visits before paying for any cuts.
  No conjugation pass. This can affect conflict misses only.
* **V3 — translation overlap in one band.** When a consecutive thin
  ramp maps a constant-code destination interval forward by one, issue
  disjoint paired edges inside the overlap, skipping the second visit.
  Both edge labels and both landings are known from one ramp. Preserve
  the mark, interval ends and anchors. No new graph pass or local estimate
  of an alternating oracle (21, 132, 139). Cap the saving by all eligible
  translations even before fixing anchors.
* **V4 — visiting-order literal pairs.** A chase lane combines adjacent
  ASCII literal codes as a single tagged u16 when both fit seven bits.
  Keep a two-code escape and leave odd page and segment tails alone.
  Spelling recognises the tag and writes the two bytes at once. Charge
  the packing and length dependency inside each lane. Unlike LF doubling
  this saves no chase hop, and no pre-tour producer guesses a successor.

## Spelling and settlement

* **S1 — type bit from sealing.** Reserve bit 13 of the code for LONG
  when bit width and actual slot count allow it. Pass it in the real
  edge and u16 page. Test it before indexing widths and mask it off on
  the long path. Keep old slot lengths and the full copy. Price only the
  displaced load and earlier resolution of its dependent branch, not a
  vanished misprediction. The earlier packed-width attempt (105) changed
  the slot contents.
* **S2 — tail slack owned by the dictionary.** Seal long bytes with a
  31-byte readable tail at the end of the whole tape. Give output the
  same writable guard, checked against unread pages. Copy a rounded
  number of forward 32-byte chunks, advancing by the exact length. A
  boundary conflict uses the old copy. Count duplicate vectors removed
  from PB6 and every guard. No width change on short words.
* **S3 — output bound per chase page.** Count the exact raw spelling
  length as the lane closes each page using a shadow width table, including
  full LONG lengths. Supply one bound to the consumer. Where
  `raw_size + 15` fits, preflight once in place of the per-LONG checks.
  Retain the guarded path otherwise. Debit the table and the reduction.
  Contrast the global position fold on lines 162–164.
* **R1 — clean interior certificates.** Sealing records whether a long
  word contains a quartet. Pass its clean interior interval to settle.
  Keep scanning both three-byte seams and all short bytes. Skip comparisons
  only for fully covered 64-byte chunks, and keep all CRC folds. Charge
  the dictionary scan and a ticket per long visit. This preserves the
  unchanged bulk CRC, unlike lines 121 and 154.
* **R2 — return the clean prefix on detection.** On the first possible
  quartet, the fused CRC producer returns the state before its last
  fully clean vector and that vector's offset. Resume ordinary run
  discovery and CRC there, rechecking a whole vector at the seam.
  Zero credit on a dirty final seam, misses or a prefix too short to
  reuse. Charge partial reduction and transfer on each qualifying tile.
  No speculative output edits.
* **R3 — unfinished CRC across clean tiles.** Page settlement carries the
  unreduced lane registers and at most 63 uncommitted bytes into the
  next clean call. Flush at runs, finalisation and refusal. Compare the
  reduction count of **adjacent** clean calls with the cost of carrying
  state and a seam. Unlike V2/V6 (199–200) this seeks fewer reductions,
  keeping the reduction itself unchanged.
