# Rechecking the pending-word boundary before grouped ranking

**Checked (pins).** The source checkout and every unqualified path below are at
`9148c8b1b9ce599bcec40fca8c689ec037de35da` (M), the master pin taken at entry.
J abbreviates `docs/journal/2026-12-05-algebra-of-computational-structures`.
The unmerged wiring-order result was read from
`1f9dcf78d9369c949d54a4c40f018f08009578cb` (R), under `J/row-wiring/` and
`J/which-wiring-orders-can-feed-a-segment.md`; those files are absent at M.
The twelve corpus windows and their manifest are at
`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a:windows/wikidata-20261019/`.

**Checked (input and method).** Each of the twelve local input windows matched
its manifest SHA-256. The prepared corpus has 431 recovered blocks; the
manifest's reconstructed compressed-stream hash is
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
The shared recovery used `M:J/assembly-checks/assembly_open_prepare.py`.
This audit used the resulting `blocks/` and `column.o`, built from
`M:J/assembly-checks/assembly_open_census.cpp`. It independently ran both
consumer-reordering corpus algorithms below. The compiler was Debian GCC
14.2.0; Python was 3.12.16. These runs establish exact outputs and integer
counts, not a transferable elapsed-time result.

## The lower bound and the concrete slot replay

**Checked (finite tests).** Running
`python3 J/consumer-reordering/check_patches.py` reproduced:

```text
relaxed_circles 9840
relaxed_masks 488280
text_vocabulary_pairs 5332
whole_word_partial_schedules 581365
```

**Checked (corpus).** `native_slots.cpp` reconstructed the pre-RLE1 bytes,
decoded bytes and stored block CRC for all 233 admitted Open blocks. Its
complete ledger was byte-identical to `M:J/consumer-reordering/native.tsv`.
`patch_census.cpp` regenerated all 233 rows byte-identically to
`M:J/consumer-reordering/patches.tsv`. Rebuilding with `-DVERIFY_SWEEP`
selected the direct rescanning implementation from `check_sweep.hpp`;
it independently regenerated the same ledger on all 233 blocks. The two
algorithms share the original-column recovery and vocabulary matcher.
The SHA-256 values were:

| Checked file | SHA-256 |
|---|---|
| `J/consumer-reordering/native.tsv` | `1068232aaa0d2e4a694214e1fcab5cc64d9c967814389c8fda0e223d7718cedc` |
| `J/consumer-reordering/patches.tsv` | `88aaecc45caf2a8cda189e051204f9cb02f6ef46da64babe90df5f81429da8d3` |

**Checked (aggregation).** `M:J/consumer-reordering/summarize.py` reproduced
the published split totals. An independent CSV pass checked each row's
`direct + stored = tokens`, `empty_probes + 16 = direct`,
`slot_place_B = slot_occupied_read_B = 4 * stored`, and
`payload_B = 8 * tokens`. It also checked that
`pieces_w0 - pieces_w4096 = 4096` on every row. The pending bound with sixteen
pieces has minimum 39,039 on block 231, median 54,927, maximum 179,942 on block
270, and x4 sum 57,903,388. With 4,096 pending occurrences the minimum piece
bound is 8,736. Sources: `M:J/consumer-reordering/{patches.tsv,native.tsv}`.

**Checked (the accounting distinction).** The replay has 26,567,581 native
words on distinct x1 blocks and 106,270,324 on x4. Exactly 38,746 x1 arrivals
expand directly: fraction `0.0014583939727143393`. The following are logical
access bytes on x4, recomputed from `M:J/consumer-reordering/native.tsv`:

| Checked quantity | Bytes |
|---|---:|
| Supplied code IDs read | 425,081,296 |
| Supplied ordinals read | 425,081,296 |
| Supplied headers read | 119,296 |
| Online slot initialization + placement + occupied/empty reads | 1,274,564,304 |
| Delayed slot scatter once + sequential read once | 850,162,592 |
| Logical slot traffic removed by waiting | 424,401,712 |
| Pre-RLE1 byte extent on Open blocks | 838,790,648 |
| Decoded byte extent on Open blocks | 838,765,216 |

**Cited scope, checked in code.** The roughly 851 MB baseline counts the
delayed scheme's slots alone. It does not include its positions, code input,
headers, spelling lookup, pre-RLE1 staging, RLE1, CRC or caller delivery.
The delayed scheme uses the same supplied placements as the online scheme.
The offline `record()` in `M:J/consumer-reordering/native_slots.cpp` builds
dense FL, follows the entire primary lap, and computes the segment ordinal
and byte lengths there. `replay()` consumes those coordinates but does not
acquire them. Substituting `record()` into a decoder restores the traversal.
The proof and accounting are given in
`M:J/consumer-reordering/native.md` and
`M:J/how-many-words-must-wait-during-open-wiring.md`.

**Proved scope (reviewed).** The compulsory-end bound counts word occurrences
that cannot yet belong to a capped number of contiguous final pieces. At a
byte-bucket cut the late compulsory bytes split the lap into gaps; F pieces
cover at most the F heaviest gaps' early compulsory ends. The relaxation
allows arbitrary placement, arbitrary pending order, arbitrary origins and
free joins of adjacent pieces. It does not force one stored record per
pending occurrence. The note's alternating-literal example explicitly
allows a counter and a placement rule to name many occurrences. Therefore
this result is neither a descriptor-count bound nor a DRAM/pass lower bound.
Source: `M:J/how-many-words-must-wait-during-open-wiring.md`, checked by the
independent finite masks and concrete schedules above.

## Companion obstructions

**Checked (original order).** The Python suite
`M:J/wiring-order/check_terminal_order.py` reproduced 37,869 marked laps,
31,008 short-lap cases, and 1,176 direct FIFO output cases. Independently
aggregating `M:J/wiring-order/by-block.tsv` gave 17,794,044 compulsory ends
among 26,567,581 native returns, minimum 302 disjoint sixteen-queue witnesses
on block 061, all 233 blocks rejected, 81 rejected under the additional
bucket-permutation certificate, and 420,956 surviving x4 witnesses after
the sixteen-cut allowance. Ledger SHA-256:
`b367711d1ab3406a432acf1dcfdeae0b9da348cbcd7a7bff101db5ab8be1bd5d`.
This audit reaggregated that ledger and ran its finite proof checker; it did
not rerun the original full corpus counter separately from the patch census.

**Checked (incoming words).**
`M:J/return-word-routing/check_return_words.py` reproduced 30,557 sections
and 95,213 starts, including the periodic examples. The existing word ledger
hash was
`b86b71a1d6323780f2befad7f71b90b329bd44dfc6a830481bf8c5fcf880dd60`.
This establishes the finite inverse check; no new whole-corpus packed-index
benchmark was run in this audit. Source:
`M:J/recovering-open-returns-from-incoming-words.md`.

**Checked (wider words).** The C++ finite suites at
`M:J/source-byte-extensions/{check_pair_windows.cpp,check_parse_windows.cpp}`
passed with the published totals: 119,469 legal widened circular parses,
555,390 interval comparisons, 353,862 window/width comparisons, 39,564
positive certificates, 18,090 full closure-list comparisons and 90,579
checks against actual legal parses in returned windows. Independently
aggregating `M:J/source-byte-extensions/greedy-windows.tsv` gave 9,711
disjoint intervals, minimum 22 on a block, all 233 blocks rejected, and
23,932 surviving x4 intervals after sixteen cuts per block. The listed
number of end offsets equalled `certified` on each row. This audit did not
rebuild the instrumented grammar inventories. The reviewed theorem concerns
the exact listed alphabets, ascending terminal-byte order and whole-word
append-only queues; it does not constrain arbitrary reserved-slot rules.
Source: `M:J/when-every-word-end-can-move.md`.

**Checked (all interleavings, distinct pin).** The finite C++ suites from
`R:J/row-wiring/test_{terminal,saturated,propagation}.cpp` and its `toy.py`
passed: 93,236 terminal cases; 43,180 circular occurrence counts; 3,016
native-or-refactored cyclic parses; 3,222 producer tapes; 588,264 free-site
counts; 2,730 inventories; 16,380 exact cyclic parses; 1,214 propagated
inventories; 31 marked-lap examples. The h=17 toy forced seventeen fragments
on 71 bytes. The ledger hash was
`f4e23f063548ed6c1787ff48a6313af1048f8cdae892fb506779f1eaa7ad8150`.
Independent aggregation of `by-block.tsv`, replacing the two follow-up rows
with `propagation.tsv`, reproduced rejection of 233 blocks in forward order,
232 with independently chosen bucket directions, and 114,476 surviving x4
forward-order conflicts. Block 056 has exactly sixteen orientation
conflicts and is undecided. This audit did not rebuild the row-wiring corpus
inventory. Source: `R:J/which-wiring-orders-can-feed-a-segment.md`.

**Proved scope (reviewed).** The interleaving argument assumes the physical
positive-length whole-word items are supplied once and their total length
is exactly the lap length. Consequently every item is used. A saturated
spelling's supply equals all of its possible circular sites, forcing every
site; its projection onto one final-byte bucket must preserve that bucket's
internal order. This obstructs every cross-bucket interleaving. It is not a
claim that a different multiplicity representation requires all occurrences
to have individual coordinates. Source: `R:J/row-wiring/saturated.hpp` and
the note cited immediately above.

## What an exact grouped handoff still owes

**Cited, checked against the consumers.** A proposal using fewer group ranks
must account separately for: identifying each group's members without the
reference text-order walk; storing or regenerating their internal order;
adding their actual word lengths to determine group and member byte offsets;
finding the order and byte offsets of groups; delivery accesses and expansion
of the actual words; and the unchanged ordered RLE1 and CRC obligations.
Neither the all-233-block slot replay nor its lower bound gives any of those
facts to a real constructor. The online proof grants the positions and
lengths as inputs. Sources: `M:J/consumer-reordering/native_slots.cpp`,
`M:J/consumer-reordering/native.md`.

**Cited exactness boundary.** All new corpus checks above concern the admitted
full marked laps of valid Open blocks. A decoder change must preserve bounded
fallback, short/multiple cycles, invalid primary-index rejection, RLE1 errors,
block/stream CRC errors, and observable output/error order. The current lane
consumer calls its scalar emitter when its bounded walk or cycle checks fail,
and handles the marked cycle plus repetition. These valid-block CRC checks
do not certify a future integrated path. Sources: `M:src/open/lanes.rs`,
`M:src/lib.rs`, `M:src/rle.rs`, and `M:frontier/DECODER.md`.

**Cited measurement boundary.** `M:J/consumer-reordering/receipts.md` reports
the measured copy-free ideal-MTF arm at 1.097 decimal GB/decode and the
restored-MTF arm at 1.298 GB/decode. It reports the latter at 82.75 ms against
a target of 83.8800784 ms, hence about 1.13 ms of median headroom. Those are
receipt citations, not new timing measurements from this audit. They must
not be added to or subtracted from logical slot-byte counts to infer a DRAM
delta. Both reserved-slot deliveries have unmeasured DRAM and wall deltas.
Nothing in this audit establishes a memory-pass bound by counting maps.

## Reproduction commands

**Checked commands.** With a checkout at M and recovered blocks as above,
set J to the directory abbreviation and W to an output directory containing
`column.o` and `blocks/`. The following produced the byte-identical ledgers.

```sh
python3 "$J/consumer-reordering/check_patches.py"
c++ -O2 -std=c++17 "$J/consumer-reordering/native_slots.cpp" "$W/column.o" -o "$W/native"
"$W/native" "$J/return-word-routing/open-word-counts.tsv" "$W/blocks" > "$W/native.tsv"
cmp "$W/native.tsv" "$J/consumer-reordering/native.tsv"
c++ -O2 -std=c++17 "$J/consumer-reordering/patch_census.cpp" "$W/column.o" -o "$W/patches"
"$W/patches" "$J/return-word-routing/open-word-counts.tsv" "$J/wiring-order/by-block.tsv" "$W/blocks" > "$W/patches.tsv"
cmp "$W/patches.tsv" "$J/consumer-reordering/patches.tsv"
c++ -O2 -std=c++17 -DVERIFY_SWEEP "$J/consumer-reordering/patch_census.cpp" "$W/column.o" -o "$W/sweep"
"$W/sweep" "$J/return-word-routing/open-word-counts.tsv" "$J/wiring-order/by-block.tsv" "$W/blocks" > "$W/sweep.tsv"
cmp "$W/sweep.tsv" "$J/consumer-reordering/patches.tsv"
python3 "$J/consumer-reordering/summarize.py"
python3 "$J/wiring-order/check_terminal_order.py"
python3 "$J/return-word-routing/check_return_words.py"
for test in check_pair_windows check_parse_windows; do
    c++ -O2 -std=c++17 "$J/source-byte-extensions/$test.cpp" -o "$W/$test"
    "$W/$test"
done
```

**Checked commands at R.** Copy `R:J/row-wiring/` to a separate directory Q
without changing the master checkout, then:

```sh
for test in terminal saturated propagation; do
    c++ -O2 -std=c++17 -Wall -Wextra -Werror "$Q/test_$test.cpp" -o "$W/test_$test"
    "$W/test_$test"
done
python3 "$Q/toy.py"
```
