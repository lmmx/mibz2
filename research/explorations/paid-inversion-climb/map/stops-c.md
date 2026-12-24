# Prior STOPs, slice c: `frontier/dead-ends.tsv` lines 192-285

Mapping worker report for `explore--paid-inversion-climb` (`map/`, slice c). Read-only: no timing, no
census re-run, no `src/` read beyond what the evidence quotes.

## Scope and provenance

- Source: `frontier/dead-ends.tsv` at origin/master `10ffe9de` (file last changed by `bbab140f`,
  2026-12-24 13:59:59Z). The file has 285 lines (header plus 284 rows), so the requested range 192-286 is
  lines **192-285: 94 rows**, every one with the four fields `claim / verdict / what it showed /
  evidence`. Read in full with `sed -n '192,285p'`.
- Verdicts in the slice: **64 STOP, 27 KILL** (L210-L235, L245), **1 NOT CALIBRATED** (L193), **1 null**
  (L263), **1 SMALL GAIN, not put forward** (L281).
- **45 rows are [INV]** (Pass 1 through spelling, or an alternative inversion): L192, L195, L210-L226,
  L237-L251, L257, L268-L271, L275-L277, L281-L283.
- `L###` is a line of `dead-ends.tsv`. Evidence is cited as `path:line`. **Caution:** "row N" references
  *inside* rows and evidence are relative to the commit at which they were written. Example: the
  seq-rank-settle RESULTS.md link to `dead-ends.tsv#L243` at `db20935f` is today's L253
  (single-thread-fused-settle). Today's L243 is a different row. Several rows here cite "row 101", "row 121",
  "row 141", "row 171", "row 177", "row 181" and "row 185". Today those line numbers hold unrelated rows.
  Resolve such references by id, never by today's line number.

### Units

The campaign's whole call is fresh `decode_parallel` x4, `direct` route, 0.5.35 profile: **352.7 x1 CPU ms**,
about 146.8 ms modelled wall. The bar is **10.58 ms x1**. The conversion is r = 146.807/352.7 = **0.4162 wall-ms
(x4, ten threads) per x1 CPU ms**. It is the same r = 0.416265 that `research/synthesis/suffix-cut-union/README.md:387`
uses, and the same 11.05 ms wall per ns/row over 26.57 M retained rows as `docs/journal/2026-12-22-psi-closure-decay.md` §6.5.
So x1 ms ≈ wall ms / 0.416 ≈ (% of the fresh call) × 3.527. Rows measured on another basis (one-thread
decode, VM workers, warm S\*) convert only roughly, and those conversions are marked "≈".

Binding-cost tags (used in the index and the live lessons):

| tag | meaning |
|---|---|
| CHAIN | a dependent latency chain sets the time |
| ISSUE | the loop is issue/uop-bound |
| MISP | data-dependent branch mispredictions |
| BOOK | per-visit or per-row bookkeeping added by the mechanism |
| CONSTR | producer/constructor cost exceeds the downstream saving |
| COVER | the eligible population is too small |
| SHARE | the stage share is too small (Amdahl) |
| XFER | an isolated, VM or one-thread gain does not transfer |
| MOVE | the cost moves to another stage instead of disappearing |
| OOO | the targeted work is already hidden by out-of-order overlap |
| MEM | memory, cache-footprint or store-port traffic |
| SPILL | register pressure, spills, ABI |
| LAYOUT | default vs JCC-32B fragility |
| FT | first touch or page provisioning |
| FRAG | memory fragmentation or huge-page availability |
| MODEL | model or price error |
| NOISE | unresolved |
| ISA | the target lacks the instruction |

## Index (all 94 rows)

The ceiling column gives the row's own best bound, converted to x1 ms on `direct` where the row allows it.
"regress" means every arm was slower. "kept" means a sibling arm survived.

| line | id (short) | group | INV | verdict | binding | ceiling / outcome (x1 ms) |
|---|---|---|---|---|---|---|
| 192 | instruction-count-ideation r3 (elim reshapes) | construction | INV | STOP | CHAIN, MISP | 0 (null) |
| 193 | model-calibration L3 | other | | NOT CALIBRATED | MODEL | n/a |
| 194 | worker-resident-decode | output memory | | STOP | FT (dup. of lent) | 0 vs lent |
| 195 | zero-outq-transfer | spelling | INV | STOP | SHARE, MISP | regress; LONG memcpy 1.30% Ir |
| 196 | mtf-dense-ranks-wikidata | MTF/RLE2 | | STOP | SHARE | free oracle ≈10.3 |
| 197 | whole-output-provisioning (a) THP | output memory | | STOP | FT, FRAG | regress |
| 198 | whole-output-provisioning (b) helpers | output memory | | STOP | FT, MEM | regress |
| 199 | mtf-front V1/V1f | MTF/RLE2 | | STOP | ISSUE | regress |
| 200 | mtf-front V2 cold_path | MTF/RLE2 | | STOP | OOO (no-op) | null |
| 201 | mtf-front V3/V3b | MTF/RLE2 | | STOP | XFER, SHARE | ≤≈4 (model, i9 untested) |
| 202 | mtf-front V4 | MTF/RLE2 | | STOP | OOO, MOVE | regress |
| 203 | mtf-front V5/V5w | MTF/RLE2 | | STOP | MEM, COVER | regress |
| 204 | settle-crc V1 | settle | | STOP | MODEL, SHARE | <1 |
| 205 | settle-crc V3 | settle | | STOP | NOISE, SHARE | <1.6 |
| 206 | settle-crc V2 | settle | | STOP | SHARE | ≈1.3 |
| 207 | settle-crc V6 | settle | | STOP | SHARE | ≈1.6 |
| 208 | settle-crc V4 | settle | | STOP | SHARE | ≈1.6 |
| 209 | settle-crc V5 (VPCLMULQDQ) | settle | | STOP | ISA, SHARE | ≈2.9, not on i9 |
| 210 | spelling P1/P2 | spelling | INV | KILL | SPILL | regress |
| 211 | spelling P3-P5, T3/T4 | spelling | INV | KILL | MISP, CHAIN, LAYOUT | kept P6/T5 |
| 212 | spelling T2 | spelling | INV | KILL | MISP, SPILL | regress |
| 213 | spelling T1/T6 | spelling | INV | KILL | LAYOUT | kept T5 |
| 214-223 | pass1 V1-V16 (10 rows) | Pass 1 | INV | KILL | ISSUE, SPILL, LAYOUT | ≤≈3.5 |
| 224 | branch-mispred BM1-BM6 | construction | INV | KILL | CHAIN | regress |
| 225 | branch-mispred BM7/9/10 | construction | INV | KILL | MEM (store port) | kept BM8 |
| 226 | branch-mispred PB2-4/TB2-4 | spelling | INV | KILL | CHAIN, MEM | kept PB6/PB8 |
| 227-235 | huffman V1-V9 (9 rows) | Huffman | | KILL | CHAIN, OOO, SPILL, MOVE | 0 |
| 236 | huff-run-end-rewind | Huffman | | STOP | MOVE, SHARE | oracle ≈1.1 |
| 237 | elimination V6 port (i9) | construction | INV | STOP | XFER, MOVE (memset) | measured 0.4-0.7%; V6b ships |
| 238 | width-queue-transfer | wiring | INV | STOP | XFER, BOOK | 0 (1.0029) |
| 239 | carried-facts (29 handoffs, W1, R1) | wiring | INV | STOP | BOOK | <1% each |
| 240 | rank-gap-streams B1/B2 | wiring | INV | STOP | COVER, MEM | ≈2.2-2.3 |
| 241 | destination-first run-space tour | chase | INV | STOP | CHAIN (n hops) | net loss 53.5-174.4 |
| 242 | anchor-first lanes | chase | INV | STOP | MEM (L2 links) | ≤17.5 (all-L1, unreachable) |
| 243 | one-computation inverse+RLE1+CRC | settle | INV | STOP | COVER, SHARE | ≤7.2 |
| 244 | long-visit control-flow ceiling | spelling | INV | STOP | MISP, FT | superseded by L257 |
| 245 | uniform-64 one-pass dispatch | spelling | INV | KILL | XFER, FT | 0 at 4T |
| 246 | strip without arena node | construction | INV | STOP | CONSTR, SHARE | ≤24.9 erased; ≈2.2 real |
| 247 | schur-strip-complement terminal | construction | INV | STOP | COVER, BOOK | regress (1.29-1.37×) |
| 248 | gap-unimodular | chase (alt. inversion) | INV | STOP | MEM | reads ≥343.7 vs 262.4 budget |
| 249 | psi pull-form literal-pair patch | wiring | INV | STOP | CONSTR, SHARE | free ≈10.1; net ≈3.6-4.6 |
| 250 | psi plain wiring from monotonicity | wiring | INV | STOP | SHARE | ≤≈4.3-4.6 |
| 251 | psi coalesce literal bands at seal | wiring | INV | STOP | SHARE, CONSTR | ≈0.7-1.3 gross |
| 252 | Huffman→MTF handoff bound | MTF/RLE2 | | STOP | SHARE, CONSTR | ≈2.3 |
| 253 | single-thread fused settle | settle | | STOP | FT | null |
| 254 | first-call K2 NT stream | output memory | | STOP | FT, MEM | regress |
| 255 | direct-prefault-block (i9) | output memory | | STOP | FT, MEM | regress |
| 256 | direct-prefault-128k (i9) | output memory | | STOP | FT, MOVE | unresolved 0.991 |
| 257 | long-visit kernel ceiling (i9 PMU) | spelling | INV | STOP | SHARE, FT | visits ≤14.5-14.8; control ≤6.3-7.1 |
| 258 | flush-bitmap-handoff | MTF/RLE2 | | STOP | CONSTR, SHARE | regress |
| 259 | epoch-edge scratch ownership | scheduling | | STOP | MOVE, SHARE | ≤≈2.5 |
| 260 | contended first touch (i9) | output memory | | STOP | FT (floor) | floor ≈30-41.6 |
| 261 | shared-cache-residual cap ≥0.33n | fallback | | STOP | CONSTR | 0 on x4 |
| 262 | local-finish T (teardown) | scheduling | | STOP | MOVE, SHARE | ≈0 |
| 263 | local-finish E/O (early length) | scheduling | | null | NOISE | oracle ≤≈10.9, CI spans 1 |
| 264 | page-install tile-uffd-copy | output memory | | STOP | FT | VM 0.953, unresolved |
| 265 | symbol-counted-jumps | Huffman | | STOP | CONSTR (dense) | impossible oracle ≈19 |
| 266 | page-install settle-then-install | output memory | | STOP | MEM (L2), FT | VM 0.933; i9 -5% w/o install |
| 267 | difficult-block-fallback | fallback | | STOP | COVER, SHARE | ≈0 on Wikidata |
| 268 | enwiki-fallback-route | fallback | INV | STOP | CONSTR | enwiki only |
| 269 | capture refusal raise-hit-limit | fallback | INV | STOP | CONSTR | regress |
| 270 | suffix-cut-union | construction | INV | STOP | CHAIN, SHARE | ≤2.84 |
| 271 | chase-lane-drain | chase | INV | STOP | BOOK | ≤≈4.6 |
| 272 | crc-sparse-frobenius-fold | settle | | STOP | MEM, SHARE | ≤≈4.9 |
| 273 | owned-huge first touch R/G | output memory | | STOP | FRAG | speed pass, frag fail |
| 274 | owned-huge first touch A | output memory | | STOP | FRAG, NOISE | unresolved |
| 275 | chase-prefetch-under-spelling | chase | INV | STOP | BOOK | regress at i9 latencies |
| 276 | radix-inline-wire | wiring | INV | STOP | CONSTR | ≤≈21.4 gross; constructor +46.8-48.1 |
| 277 | wired-link-encoding | wiring | INV | STOP | CHAIN, BOOK, SPILL | ≈1.8 |
| 278 | chunk-congruent placement | output memory | | STOP | MOVE, COVER | oracle 0.97-1.00 |
| 279 | fixed-trip-group-lookups | Huffman | | STOP | MISP (overflow) | regress |
| 280 | calling-thread scratch zeroing | output memory | | STOP | SHARE, MODEL | one-thread only |
| 281 | front-written rank table | fallback | INV | SMALL GAIN | SHARE, MOVE | enwiki only |
| 282 | synth-holes nested-strip-composition | construction | INV | STOP | MISP | hole 39.8; body 1.97× |
| 283 | synth-holes twin-copies | chase | INV | STOP | BOOK, MISP, COVER | oracle 96.2; paid -54 |
| 284 | seq-rank-settle X | settle | | STOP | FT/MEM (alloc) | one-thread reader |
| 285 | seq-rank-settle small blocks | settle | | STOP | CONSTR (refusals) | one-thread reader |

---

## 1. Huffman / scan (campaign stage: scan + Huffman 41.6 ms x1, 11.8%)

Common to L227-L235: copied-kernel VM screen of `Huff::decode_run` at `a3dff72abe`, 15 rotated rounds, exact on 431 Wikidata + 52 text
blocks, bar ≤0.970 in both builds. Ratios are paired vs verbatim A (Wikidata default/JCC-32B; text default/JCC-32B).
Journal: `docs/journal/2026-12-19-hot-loop-chain-huffman.md`. The harness is on branch `research/hot-loop-chain-huffman-harness`
@ `2c2f5bb8cd`, which is not in the local object store.
The journal's diagnosis: the loop sits on the canonical-Huffman chain floor (bit buffer → 5-cycle LUT load → shift,
about 7 cycles a lookup). No spill, partial-STLF or reload hazard is on the critical path.

- **L227 V1: batch slow step outlined as one by-value `#[cold]` call (SYM256 included).** KILL. 0.9859/0.9976, text
  0.9991/0.9889. Batch rsp refs 3→5. Binding **CHAIN**: the 4-lookup batch is bound by the bit-buffer chain
  (shr, 5-cycle LUT load, shlx: 7 cycles a lookup; llvm-mca 95.65% register dependency), which no spill fix touches.
  Rescue: lookup positions from somewhere other than the chain (see L265 for the price of that).
- **L228 V2: root-LUT index by shrx with a hoisted opaque register count.** KILL. 0.9966/0.9876, text 1.0049/0.9948.
  llvm-mca credits the removed mov, but Raptor Cove and Skylake already eliminate it. The count costs a register: batch
  rsp refs 3→9, Ir/sym 10.61→11.65. Binding **MODEL + SPILL**. Rescue: none on this chain.
- **L229 V3: batch refill bounds test as one compare against a hoisted limit.** KILL. 0.9979/0.9917, text 0.9971/0.9815.
  Binding **OOO**: the refill's two predictable branches are off the chain.
- **L230 V4 = V1+V2+V3.** KILL. 1.0042/0.9871, text 0.9919/0.9835. llvm-mca's 32.6→29.7 cycles a batch does not appear
  on silicon. Binding **MODEL, CHAIN**.
- **L231 V5 = V4 + the run's tail in one loop.** KILL. 0.9923/0.9895, text 0.9945/0.9980. **CHAIN**.
- **L232 V6 = verbatim + tail in one loop.** KILL. 1.0061/0.9868, text 1.0060/0.9962. Batch rsp refs 3→1 and kernel rsp
  refs 0.66→0.45/sym at A's time. Binding **OOO**: off-chain stack traffic costs nothing.
- **L233 V7: one batch pipeline across all of a block's coalesced runs** (per-step c≤left test; run end, straddle and slow
  entries through one by-value cold call). KILL. 1.0666/1.0753, text 1.0906/1.0866. Per-run cost 59→34 ns, but
  per-symbol cost 1.05→1.39 ns: three more live values spill the table and batch pointers every batch. Binding **SPILL + MOVE**.
- **L234 V8 = V7 with the run boundary inline.** KILL. 1.0152/1.0419, text 1.0113/1.0294. Per-run 33 ns, per-symbol
  1.34 ns: the run boundary's price (43-59 ns a run, 22-30% of Wikidata Huffman time) moves into the symbols.
  Binding **MOVE**. *Price correction:* `docs/journal/2026-12-24-huffman-ceilings-reconciled.md:1-25` (outside this slice)
  says the 43-59 ns is a regression coefficient. Measured directly, a boundary costs about 30 ns, 14-19% of Wikidata
  Huffman time. Recovering it "needs each run's lookup count before the run is decoded, and that count comes out of the
  chain".
- **L235 V9 = V8 with the boundary test per batch.** KILL. 1.0098/1.0330, text 1.0372/1.0377. One branch per run still
  mispredicts (a run's end is data), and the split batch adds stack traffic (2.10 rsp refs/sym). Binding **MISP + SPILL**.
- **L236 decoder-composition--huff-run-end-rewind.** STOP. Batches overrun a selector run's end, then rewind branchlessly
  by summed code lengths. Exact on 564 blocks of five corpora and 20,000 malformed cases. The best deployable arm, W4a,
  on 215 held-out Wikidata blocks is 0.9962/1.0064 (bar 0.970); text 1.0044/1.0111, random 1.0124/1.0100. Overrunning
  cuts modelled mispredictions 4.0→2.4 a run, but the late exit, wasted lookups and rewind latency give the time back.
  An oracle that supplies every run's exact batch count free reaches only 0.9740/0.9729 on Wikidata (text 0.9523/0.9592),
  about 0.3% of a one-thread Wikidata decode (≈1.1 ms x1 as 2.6% of 41.6). Binding **MOVE + SHARE**. Rescue: none on this
  chain. Scope: B=10, K≤3 tables, 4-lookup batches, one Xeon VM.
- **L265 decoder-composition--symbol-counted-jumps.** STOP. AVX2 threshold compares give the code length J1 at every bit
  position. Byte shuffles compose jumps of exactly 2 and 4 codewords. Symbols come from the root table, off the chain.
  Exact on 431 W + 52 text. The full decoder P runs at 1.81-1.92 of production on Wikidata and 2.03-2.10 on text
  (bar 0.92/1.00). Dense work alone: D1 0.38-0.39, D2 0.47-0.48, D4 0.61-0.62. P0 (jumps and walk, no symbols) is 1.545.
  Oracles: O2 (every root lookup's position and count free) 0.53-0.54; O1 (every symbol's position free, one lookup a
  symbol) 0.81-0.85. `research/composition-probes/symbol-counted-jumps/README.md:18-56`: only one bit position in 3.75 is
  on the path, so D1 + O2 = 0.92 before anything finds which, and P0 is 0.93 above D4. Binding **CONSTR** (dense
  per-bit-position work) plus walk cost. Rescue: a boundary producer that costs ≤0.38 of production's time and yields
  *lookup* positions, not symbol positions. O1 leaves only a 0.07-0.08 budget. AVX-512 or a cheaper length function was
  not tried. Even the unattainable O2 is worth about 5.5% of a one-thread decode (≈19 ms x1).
- **L279 decoder-composition--fixed-trip-group-lookups.** STOP. Every 50-symbol selector group runs in 25 lookups of exactly
  two symbols, on a production table built without triples, chosen per table from the code lengths. There is no count,
  tail or run-end branch. Exact on 564 blocks and 6,000 malformed cases. It is slower: on 215 held-out Wikidata blocks
  1.033/1.037 with the overflow out of line and 1.043/1.060 inline at the best threshold, and 1.59/1.62 with every table
  fixed (bar 0.970). A pair past the 10-bit root occurs 2.98 times a group on Wikidata (3.72 on text; 1.03 and 1.67 even
  at 12 bits) and costs about 23 ns. A fixed group with no overflow is only about 3-5 ns cheaper than production's
  88 ns, whose triples already need 23.96 lookups a group. The 43-59 ns per-run coefficient measured 12-24 ns here.
  Binding **MISP/overflow + loss of triples**. Rescue: 11- and 12-bit roots were counted, not built.

Group verdict: no Huffman mechanism in this slice has a paid ceiling near the bar. The chain floor is binding. The only
large figures are oracles that need the chain's own output.

## 2. MTF / RLE2 (32.5 ms x1, 9.2%), with the Huffman→MTF handoffs

- **L196 mtf-dense-ranks-wikidata.** STOP. Tests any MTF list representation (#3505's cumulative-end dense-rank recency
  buckets or another), bounded by an exact oracle with every list move removed. Removing every move saves at most 2.97%
  of one-thread Wikidata decode (front 41.8 ms vs move-free oracle 28.5 ms, decode 448.3 ms; 0.3-6.3% per round),
  under the 8.5% floor. Wikidata's records route emits 0.072 literals per row. 98.5% of moves land within the first 32
  positions (ranks ≥32: 1.52%). #3505's selector fires on 0/431 Wikidata and 0/69 text blocks. The text bound is 8.0%.
  Binding **SHARE**: the move-free oracle is 31.8% of the front, ≈10.3 ms x1 against the campaign's 32.5 ms, just under
  the bar even free. **Host caveat:** on a Golden Cove VM with two shuffle ports, removing the move saves only 0.4% of the
  front (`docs/journal/2026-12-19-hot-loop-chain-mtf-front.md:79-92`), against 32% on #3704's VM. The i9's
  one-shuffle-port share is unmeasured. Rescue: the rest of the front (bitmaps, run lengths, records, counts, about 6%
  of a one-thread decode), or the records/random transfer `bench-recency-buckets-i9` registers.

L199-L203 share one setup: `runs::front_avx2_u8` copied-kernel screen (PLAN frozen `b5cd3c64`), Golden Cove-class VM
(family 6 model 207), 15 rotated rounds, both builds, exact on 383/383 Wikidata records-route and 52/52 text_x4 blocks.
The journal finds the front time follows its issued uops (+1-4% per added uop), with no hidden chain. Per literal:
2.65-2.71 ns, about 8 cycles. The walk is 65% of the front, about 4.5 cycles a literal for 14 instructions (`:12-30, :88-93`).

- **L199 V1/V1f: STEPS rows addressed base+displacement through an asm barrier.** STOP. +1-2 ALU uops a near move cost
  Wikidata 1.0057-1.0810 and text 1.0080-1.0530. Binding **ISSUE**. Rescue: the Skylake/Comet Lake un-lamination of
  indexed 3-operand VEX load-ops is untested on the i9, and llvm-mca does not model it.
- **L200 V2: `cold_path()` on the far move, next-word seek and long run.** STOP (null). The machine code is byte-identical
  because LLVM already laid those paths out of line. 0.9993-1.0140. Binding **OOO/no-op**.
- **L201 V3/V3b: branchless 3-shuffle near move.** STOP. Neutral on the VM (W 0.9998-1.0065, text 0.9972-1.0135).
  llvm-mca `-mcpu=skylake` gives 8.74→7.24 cycles (-17%) from a quarter less port-5 pressure. That is unmeasured on the
  i9 and worth about 1.2% of a one-thread decode at most (journal §7 lead 1). Binding **XFER (host) + SHARE**.
- **L202 V4: count RMW removed from the literal loop, counts summed from the records afterwards.** STOP. W 1.1016/1.1694,
  text 1.0995/1.1461. The in-loop RMW is hidden by out-of-order overlap (removing it outright, inexactly, saves only
  5.9%), but the post-pass is not hidden. Frame 1600→2560 B. Binding **OOO + MOVE**.
- **L203 V5/V5w: branch-free position expansion per 16- or 64-word tile.** STOP. W 1.2496-1.3372, text 1.2446-1.2930.
  32 B are stored per 8 symbols plus an unaligned count read a literal, to remove word crossings that only 2.6% of
  literals make (97.4% of successors share the word). Binding **MEM + COVER**.
- **L252 Huffman→MTF/RLE2 handoff** of finished (rank, run length) pairs, dense ranks, bitmaps or uncopied symbols, on
  the shipped u8 SymBuf at 0.5.35. STOP, bound only, no kernel. VM ceilings, exact on 383 W + 52 text: free pairs with
  one store a lookup save 1.1-1.8% of the warm Open Wikidata block worker (text 0.9-1.1%). Free bitmaps or no copy save
  under 1%. At i9 stage prices the pairs save 3.4/197.86 ms at one thread, 1.6/98.64 ms warm at ten, and about
  1.7/256.95 ms of `decode_parallel` (0.65%, ≈2.3 ms x1). Wider table entries alone cost 2.7-3.1 ms at one thread, and
  only 3.0% of runs close inside one lookup. Binding **SHARE + CONSTR**: the cheapest producer spends most of the saving
  before it does any run arithmetic (`docs/journal/2026-12-22-huffman-mtf-handoff.md:3-8`). Rescue: a producer that adds
  ≤0.12 ns a lookup with the 4 KiB table and no data-dependent branch, or an i9 S4 run clearly above 1.7%.
- **L258 decoder-composition--flush-bitmap-handoff.** STOP. The front's bitmaps are classified from each staged Huffman
  chunk as it is copied to SymBuf, so the front has no Pass 1. Pinned on #3940 (c92ce3b1), VM, one thread. Exact on 565
  blocks and 30,000 damaged blocks a build. Huffman + front-ranks front is 0.9923/1.0065 (bar 0.970), Huffman + shipped
  front 1.0048/1.0170, text 1.0146/1.0153. The flush adds 1.4/1.8 ms to Huffman and the pass it removes is worth
  0.7/1.3 ms of a 259/265 ms worker. Free-handoff ceilings: symbols and bitmaps with no copy 0.94/0.98% of the worker;
  finished (rank, width) pairs -0.35/0.82%. Binding **CONSTR + SHARE**. Rescue: target the list moves or queue writes,
  not another symbol format. The i9 is unmeasured.

Group verdict: the whole front is under the bar even as free oracles on this slice's evidence. The open uncertainty is
the list move's share on a one-shuffle-port core (L196 vs L201).

## 3. Pass 1 (34.5 ms x1, 9.8%) [INV]

Common to L214-L223: copied-kernel screen of `construct_first_slot8 + process_chunk_slot8_avx2 + take_thick` at
`a3dff72abe`. 233 Open Wikidata blocks, 16,320,934 records, exact on all pass-1 state and every output byte. 15
rotated rounds pinned on a 4-vCPU Skylake-SP-class VM. Frozen keep bar ≤0.915 in both builds plus a stack-free thin
path. Diagnosis (`docs/journal/2026-12-19-hot-loop-chain-pass1.md:76-85`): the loop is **issue-bound at about 17-18
fused-domain µops a record** (4.2-cycle issue bound), plus the thick-run call boundary on 5% of iterations. The per-byte
slot-cursor memory chain (about 6 cycles a recurrence) does not bind on average. Pass 1 is 29.6 ms of a 350-380 ms
one-core VM decode (8%), about 10% of an i9 one-thread decode. Ratios below are default/JCC-32B paired vs A.

- **L214 V1 TBL** (set1(m)+iota kept in a ymm, advanced by a 32-byte INC[w] row). KILL, 1.0195/1.0221. Two ALU uops become
  a table load, and LLVM rematerialises the table address (lea+shl) every record. **ISSUE**.
- **L215 V2 TBL + two byte loads (BYT).** KILL, 0.9616/0.9902. The byte loads help only the default build. **ISSUE/LAYOUT**.
- **L216 V3 INL** (common thick run, w>16 and 5% of iterations, handled inline). KILL, 0.9505/1.0187. It removes the
  `take_thick` boundary (9 stack args, vzeroupper, reloads), but the thin path re-reads the stack-passed `out` pointer.
  The `cold_path()` arms V7-V10 compiled identically. **SPILL/ABI + LAYOUT**.
- **L217 V4 TBL+BYT+INL.** KILL, 0.9583/0.9783. **ISSUE**.
- **L218 V6 TBL+INL + two thin records an iteration from one 32-bit load.** KILL, 1.0068/1.0470. The pair test adds a
  compare and a mask, the kernel grows to 333 insns and 84 rsp refs, and pairs break at every thick record.
  **ISSUE + SPILL + COVER**.
- **L219 V11 INL+DLT** (carry d=pos-m so a thin record updates only m). KILL, 0.9469/1.0016. **LAYOUT**.
- **L220 V12 TBL+BYT+INL+DLT.** KILL, 0.9163/0.9294 (32B min-max 0.900-0.959). The most consistent arm; it keeps one
  stack re-read and is worth about 0.6-0.8% of a whole decode at most. **ISSUE + SHARE**.
- **L221 V13 DLT alone.** KILL, 0.9579/0.9794: one add a record off an ~18 fused-uop loop. **ISSUE**.
- **L222 V14 PTR** (loop state in six register args, records walked by pointer). KILL, 0.8917 default (passes) / 0.9739
  JCC-32B (fails). At most about 1% of a whole decode. **LAYOUT + SHARE**.
- **L223 V16 PTR+TBL.** KILL, 0.9139/0.9549. **LAYOUT**.

Rescue for the group (journal `:186-200`): "fewer records or fewer iterations". Either the front emits thin runs already
grouped by byte, or a record form lets the 75% of one-row runs cost less than a whole iteration. Both are
representation changes. The journal notes that one such change only moved the work to wiring (its "row 141",
commit-relative). Porting lesson: keep loop state in register arguments.

## 4. Construction: arena, elimination, seal, strips, bands (arena 9.8 + eliminate 32.7 + seal 10.8 = 53.3 ms x1, 15.1%) [INV]

- **L192 instruction-count-ideation round 3.** STOP. Narrow elimination (`FlatSliceElim<Narrow>::eliminate::<false>` +
  `FlatSlice::put` at `ebe048eaf6`) reshaped on a copied kernel: I1 unchecked indexing, I2 Zorich batching of same-type
  runs, I3 branchless type/equality/empty-word selection, I7 tails in registers. All exact on the 233 Open blocks
  (2,668,970 steps).
  - Callgrind Ir a step: 136.1 verbatim, 87.7 unchecked (-35.6%), 91.0 Zorich, 128.0 branchless, 91.4 tails.
  - Modelled mispredicts a step: 0.96, 0.77, 1.16, 0.53, 0.77.
  - VM paired time vs verbatim (default/32B): unchecked 0.999/0.994, Zorich 1.273/1.254, branchless 1.457/1.489,
    tails 1.048/1.045.

  Binding **CHAIN**: the step is bound by its dependent chain of link reads and writes through node memory. Each step
  reads both tails' widths and words and rewrites up to eight link halves, and the next step starts from what those
  writes produced (`docs/journal/2026-12-18-instruction-count-ideation-round3.md:140-154`). Branchless selection turns a
  control dependence into a data dependence on those writes: 45% fewer mispredicts, 46-49% slower. The projector's
  fixed-rate -5.75% for I1 is in fact zero.

  Census: 37.0% equal-width steps, 39.3% side-0 wider, 23.7% side-1 wider. 27.2%/27.8% of steps have an empty word on
  each side. 0.62 concatenations a step reach the tape, averaging 20.0 B. 47% of same-type strict steps sit in runs of
  five or more.

  Rescue: fewer steps (its "row 3" bounds reordering at 1.41%), fewer link round trips a step, or removal of a whole
  stage. **Harness discrepancy to reconcile before pricing bounds-check removal:**
  `docs/journal/2026-12-19-cost-map.md:142` times an unchecked arm B at 0.760× on the VM kernel and 0.910×/0.894× on
  the i9 kernel bench (#3733), against this row's 0.999.
- **L224 branch-misprediction BM1-BM6** (cmov collapse of aw<bw / aw>bw / aw==bw on top of V6). KILL. 233/233, 100%
  state and tape exact. Paired vs V6: BM1 (side-symmetric cmov) 1.1713/1.1748; BM2 (full 3-way cmov + dummy pop)
  1.2302/1.2602; BM3 (aw≤bw unified 76.3% fast path) 1.0462/1.1011; BM4-BM6 1.1413-1.3352. Binding **CHAIN**: a cmov on
  aw.cmp(bw) puts the comparison on the critical next-node address chain and defeats out-of-order speculation over
  sticky transitions (gt→gt 65.7%, eq→eq 61.5%, lt→lt 52.8%). Rescue: only interleaving two independent blocks escapes
  the single-block chain (`docs/journal/2026-12-20-law-aware-mathematics.md:59`). Untested.
- **L225 branch-misprediction BM7/BM9/BM10** (speculative unconditional 16B/32B tape stores when wx==0 or wy==0). KILL.
  Empty-word steps are 38.26% of steps (wx==0 27.24%, wy==0 11.02%). Speculative 2×16B or 2×32B loads and stores on
  every empty-word step saturate Skylake's single port-4 store port: BM7 1.0393 vs V6 on jcc32 (0.9475 default), BM9
  1.0042, BM10 0.9820 (+1.92% Callgrind Bcm). Binding **MEM (store port)**. Subsumed by **BM8** (AVX2 32B inline put,
  inline non-overlapping AVX2 put_slow and sentinel store elimination): 0.8632/0.8953 vs V6, -21.5% Bcm. BM8 is a keeper
  and is in the shipped default as "V6b/BM8" (`research/permutation-product-probes/schur-strip-complement/terminal/README.md:12`).
- **L237 Open Narrow elimination with loop state in registers** (elimination-chain V6 ported to `src/` as
  `eliminate_narrow`, unsafe, B5 complete). STOP under the frozen i9 rule. Whole-decode Wikidata one-thread paired wall
  is 0.9928 default and 0.9960 jcc32, above the 0.985 stop (confirm needed ≤0.980). The mechanism works in place:
  `ld_blocks.store_forward` fell to 0.386×/0.396× (2.60 M→1.01 M) and instructions by 1.3%/1.6%. But cycles fell only
  0.2%/0.5% (3 M and 7 M of 1.30 G), against 2.2-2.8% projected (i9 kernel bench V6/A 0.73/0.71; VM in-situ elimination
  42.0→30.5 ms at 11.5% of wall). Binding **XFER + MOVE**. The row calls the cause unmeasured.
  **It was attributed afterwards:** `docs/journal/2026-12-19-cost-map.md:144` shows in-context V6 (#3747) cutting
  elimination 22% (34.1→26.6 ms) while `elim_construct` rose 62% (10.3→16.7 ms). `node()`'s `fill(0)` compiled to
  1,803,440 `memset@GLIBC` calls (+6.41 ms), which cancelled 85% of the loop win. V6b replaced them with direct zero
  stores, bringing construction back to +2.66 ms and the one-thread paired wall to 0.970×. The V6b i9 readback (#3764)
  is KEEP (`docs/journal/2026-12-19-anneal-trial.md:348`). Method lesson (`frontier/deltas/2026-12-19-elimination-chain-production-verdict.md:11`):
  a 25-29% isolated kernel cut bought under 0.8% of wall, so screens need an in-situ cycle share before a port.
- **L246 long-visit-residual--strip-without-arena-node.** STOP, bound-killed. Fixed per-strip work is take_thick 12.1 +
  construct 11.5 + seal/wiring 9.3 = 33 ns × 755,021 strips = 24.9 ms CPU. Erased entirely, that is 10.6% of warm wall
  and 6.9% of fresh; construction alone is 3.7%/2.4%. The producer already emits a 12 B strip record plus a 4 B
  image-order entry. `induced_with` expands each strip into 2.39 nodes (16 B each, two list appends a node), so an
  arena-free producer would still write the node data. It saves only read-back, unpack and loop headers: ≤25% of
  11.5 ns, ≲0.9% of the warm decode, ≈2.2 ms x1. Virtual nodes would add an index computation to each of the 3.54 steps a
  strip (about 21.5 ns a step on the VM) (`docs/journal/2026-12-22-long-visit-residual.md:159-180`). Binding
  **CONSTR + SHARE**: the stores are the cost. Rescue: a representation in which strips never become nodes *and* steps
  pay no index. The ground-up journal suggests "strips as edges of a band graph resolved in the wiring pass".
- **L247 permutation-product-discovery--schur-strip-complement** (two terminal operands go straight to a pair seal,
  cutoff 33 bytes).
  STOP. Of 1,647,746 nonempty joins, 164,582 are terminal on both sides at creation (9,516,949 of 32,908,218 payload
  bytes). The cutoff catches 58,313 joins and 8,530,318 bytes. The tape stop total falls 32,967,874→24,904,052 and the
  peak 313,398→254,062. Exact through dictionary, spelling, RLE1 and CRC. Through seal on 233 blocks: shipped 113.506,
  safe flat 130.984, terminal 157.390 ms, i.e. 1.28783× shipped and 1.18462× safe flat. On the last 116 blocks
  1.37121/1.22543. Whole 431-block decode 1.01788×. The terminal arm lost 9/9 constructor rounds, and 8/9 held out.
  Binding **COVER + BOOK**: only 3.5% of joins certify, and the safe tracking issues 2,668,970 extra width writes
  (10,675,880 B), more than the 9,951,392 B of tape stores saved. Two-span reads per append, a doubled price on bucket
  splits and a safe loop in place of the shipped register chain add to it (`.../terminal/README.md:119-170`). Rescue:
  certify far more joins with no per-step tracking, inside the shipped chain, which already writes survivor widths.
  Scope: safe Rust, VM, default build.
- **L270 grothendieckian-synthesis--suffix-cut-union.** STOP. Overlap two fresh predecessor chains per disjoint
  mixed-winner suffix: a named word-interval-exchange merge plus two local substitutions, proved exact
  (`research/synthesis/suffix-cut-union/README.md:87-192`).
  - Bound: at most min(top wins, bottom wins) levels can disappear. That is min(1,049,954, 632,144) = 632,144 of
    2,668,970, worth at most 1.183 ms at the S\* 4.50 ns/level allowance against the 2.974 ms needed. In x1 terms that is
    632,144 × 4.5 ns = 2.84 ms.
  - The optimal 32-name partition refunds 0.935 ms (499,359 levels) before its scalar discovery run. Exact-8 refunds
    0.515 ms (link stores 17,987,564→9,651,248); mask-8 is a 1.225 ms debit.
  - Fresh-route recomputation (`:374-402`): D = 2,036,826 dependent levels remain, so 3% needs ≤0.702 ns/level. Even
    the 1.024 ns L1 sensitivity would need 640,283 more levels removed, and at least 7,312,150 logical link stores remain
    with unlimited windows.

  Binding **CHAIN (depth floor e+max(a,b)) + SHARE**. Rescue: a different data structure, a ready copy of a future tail,
  cross-window pipelining or reduced word work. Each of these escapes the fresh-chain premise. The exact cut-union law
  and its lower logical scatter-store count are kept as useful, with no elapsed price.
- **L282 explore--synth-operation-holes nested-strip-composition** (#4010's first body). STOP. Strips become bands and
  dictionary by composing each strip with the strip or cut piece that holds its image (83.2% of images lie inside one
  strip); no arena, elimination or exit-slice copies. Exact 233/233 (the same 827,858 bands and words) with 863,799
  nodes against 1,802,974, and 1.50 M dependent operations (1,052,020 compositions + 446,349 hops) against 2.67 M steps.
  But it takes **1.971 [1.871, 1.988]** of shipped build+elimination+seal, and 2.103 after the one rescue (end pieces
  only, words grown in place), against 0.832 needed for 3%. Callgrind on 14 blocks: 1.52× the instructions and **2.57×
  the simulated conditional mispredictions**. v2 cut word bytes written from 59.2 to 12.9 MB and got slower, so copying
  was not the cost. The hole `Strips -> Bands` is budgeted at 39.8 ms (10t_par_fused, x1, after the bar;
  `research/explorations/synth-operation-holes/README.md:33`). Binding **MISP**: where an image is cut depends on the
  data, so each lookup, cut and return is a guess, while elimination's extra steps are each the same short predictable
  comparison. Rescue (README:77-78): "cut work without adding data-dependent branches; price mispredictions beside steps."
  Scope: safe Rust against unsafe shipped code, one VM, default build.

Group verdict: elimination is chain-bound, and every reshaping that adds work or data dependence loses. The paid bounds
on batching (L270, ≤2.84 ms) and on an arena-free producer (L246, ≈2.2 ms) are below the bar. The one large open budget
is `Strips -> Bands` (39.8 ms), which needs a branch-free construction.

## 5. Wiring / links (wire 13.3 ms x1, 3.8%) [INV]

- **L238 width-queue-transfer** (W1: resolve epochs while sealing and queue 16-byte tickets for widths 1-3, 4-7 and ≥8).
  STOP. Matched Rust 1.99.1 i9 full Wikidata x4 runs on top of #3780: default 98.310→98.539 ms, ratio 1.002927 (6/16
  wins); JCC32 98.900→98.804, ratio 1.000015 (8/16). The rule required ≤0.99 and <1. Forecast errors were +1.069 and
  +1.324 points, over 842,369 tickets (`frontier/deltas/2026-12-20-width-queue-transfer.md`). Binding **XFER + BOOK**:
  the local wire win (consumer 0.63×, 0.51× on JCC32; producer 1.17×) did not transfer. The carried-facts margins
  (`docs/journal/2026-12-20-astra-codesign.md:1134-1163`) put the needed gain at 3.63 ns per clipped interval against a
  1.60 ns full ticket charge. Deleting issue and exits leaves 0.425 ns/interval, below the 0.483 ns sequential 16-byte
  issue unit. Rescue: an implementation that first bounds the issue cost it can actually remove.
- **L239 decoder-composition--carried-facts.** STOP. Prices both ends of 29 same-worker handoffs at #3780; none clears
  the 1% paper screen. The eight positive paid forecasts sum to 2.990 ms on the split worker, double counting included.
  - W1 lost transfer (L238).
  - R1 (certify clean LONG word interiors at seal and skip their comparisons in the AVX2 RLE1 filter) skips only
    1,222,365 groups (73.69% of 1,658,882 ideal; 78,231,360 eligible bytes; ≤2.676 core-ms at 0.0342 ns/B). It regresses
    the held worker 5.13%/6.39% (1.05126/1.06388). Ablation on the first 117 blocks: dictionary scan +1.681/+0.957 ms;
    visit and mark **+13.738/+7.049 ms** over 835,689 visits (16.44/8.43 local ns a visit against a ~1.36 i9-ns budget);
    consulting the marks +4.577/+3.563 ms (`:767-806`).
  - V1 (successor mailbox) has the largest free ceiling, 8.907 ms, which became a 3.901 ms loss once its probes were
    charged at the mean hop price (`:1000-1012`).

  Binding **BOOK**. Rescue (`:1165-1233`): a signal cheaper than a visit marker (≤0.179 ns a visit to clear 1%), and the
  stated search criterion "eliminate a whole stream from an existing traversal while preserving the consumer's exact
  order", which is what retained ranks did. The remaining default-build gap on A1 was 10.614 ms, 0.960 ns per row.
- **L240 decoder-composition--rank-gap-streams B1/B2** (three-mask literal intervals). STOP. Intersecting the retained
  gaps of a row, its predecessor and its successor sends two-byte literal groups straight to the wiring loop (Lean
  `RankGapIntervals` proves validity). 19,213,501 eligible vertices fall into 11,695,036 groups (1.64 rows a group). At
  width 2, B2 groups average 3.14 rows and cover only **9.15% (B1) / 9.74% (B2)** of retained rows, worth 1.391/1.480 ms
  free. Measured padded writes with a free producer save 0.934-0.968 ms at 0.443-0.498 i9-ns/row, failing the 1 ms floor
  on every cell (`astra-codesign.md:338-375`); ≈2.2-2.3 ms x1. Binding **COVER + MEM**: few groups survive predecessor
  conflicts, and the scatter alone takes half the budget. Rescue: a producer with more coverage. The width-16 store
  primitive (preassigned destinations, dense consecutive input) is kept. A1 retained ranks is a separate KEEP.
- **L249 psi-closure-decay: pull-form literal-pair patch.** STOP. Mechanism: a band-level `isB` bitset, B-first wiring
  order and arithmetic pair codes, with no class lookup. Row v is deleted when u and v are forward-literal with
  byte(u)∈A and byte(v)∈B (A and B disjoint); u takes Ψ_m(v) and emits two bytes (Lean `LiteralMonotone` +
  `bipartite1Elim`). Exact 233/233 W and 2,682/2,682 distinct Open-shaped blocks; m falls 19.79%/17.75%.
  - Wiring increment 0.242/0.196 ns/row (i9-anchored, passes the 0.325 gate): order and bitset 0.088, classification
    0.057, eligible patch 0.097.
  - Post-wiring saving only 0.382 ns/row: chase 0.275, assumed proportional to hops; spelling -0.107, because spelling
    is only 4.9% faster for 19.8% fewer codes.
  - Net 1.5/1.9 ms wall, under the 2 ms rule. Free ceiling 4.2 ms wall, ≈10.1 ms x1, just under the bar.

  Binding **CONSTR + SHARE**: spelling cost does not scale with code count (`psi-closure-decay.md:139-172`).
  §6.5 corrects the earlier "17.26 ms" ceiling: it was in atlas-ms and counted stages the patch cannot save. Rescue: a
  producer that already knows B-band extents (≈0.09 ns/row), a pair-code spelling fast path whose cost scales with codes
  (≈0.3 ns/row), and a chase shown to scale with hops. The RLE metadata (`edited_length`, `rle_meta`) would also need
  updating.
- **L250 psi-closure-decay: plain wiring from literal-pair monotonicity.** STOP. The per-row step is already one
  contiguous fill per band, and a masked short-band tail only re-derives the shipped Rank 7a (0.672×/0.601× of the
  replica). Literal pairs are rank-contiguous 99.4% of the time (0.6% skip forward, mean 11.6 ranks), so literal bands
  are already maximal and the skips are about 6% of wiring. The floor (one widen per bucket) is 0.309×/0.251×, so the
  free ceiling is 1.8-1.9 ms wall of the 3.2 ms S\* wiring stage (≈0.294 ns/row), ≈4.3-4.6 ms x1, before W1's transfer
  loss. Binding **SHARE**: placing 3.5-4.9 k translation pieces is the permutation itself (`:174-214`). Rescue: none
  inside wiring.
- **L251 psi-closure-decay: coalesce adjacent literal bands at the seal.** STOP. 918 of 3,553 bands per Wikidata block
  continue the previous one (25.8%; distinct 728 of 5,443). Timed on the shipped `wire_fwd_edges` kernel: 13% cheaper on
  Wikidata (0.222-0.245→0.193-0.212 ns/row) and 9% on distinct blocks, with identical edges. That is 3.5-4.0 ns per
  removed band (8.1 distinct), not the 17 ns/band pre-branchless fit, about 0.3-0.55 ms wall gross (≈0.7-1.3 ms x1).
  Detecting each continuation at the seal costs about as much as it saves (`:258-267`). Binding **SHARE + CONSTR**.
  Rescue: a producer that yields the continuation for free, with wiring a larger share of wall.
- **L276 permutation-constructor-golf--radix-inline-wire** (one-pass four-byte radix pairs and triples on the shipped
  OutQ). STOP. Exact 233/233 in both builds. The 16-symbol arms remove ≤8.70% of held-out visits; on 13,525,480 held-out
  rows, pairs remove 1,001,867 visits (+5.02%/+6.90% model wall) and triples 1,176,057 (+5.18%/+7.70%). R (96-symbol
  single-add pairs across queue boundaries) removes 26.53% of visits, at most 6.08% of the call (≈21.4 ms x1), but its
  local constructor ratios are 7.159×/6.995× (10.68→76.46 ms). That is +1.811/+1.763 ns per original row, against an
  allowance of **0.489 ns** for a 3% gain (0.197 if the 117 ms of unexplained spelling CPU stays fixed), even with free
  dictionary and RLE1 support (`frontier/atlas/constructors/2026-12-24-radix-inline-wire.md:30-46`). Binding **CONSTR**.
  Rescue: a constructor at ≤+0.489 ns/row. A different byte ordering alone does not reopen it.
- **L277 decoder-composition--wired-link-encoding.** STOP. Producer-side encodings that put fewer bytes per row in the
  chase: C3, a 3 B link with a run-ordinal field; C2, an 18-bit packed next with a run-rank code; line-local headers;
  downstream code rebuild.
  - Census: a self-contained link needs 26-30 bits on every block (0/233 fit 24). `next` takes 17 bits on 186 blocks
    and 18 on 46.
  - The code is a step function of the source row (58.6 rows per equal-code run, ≤41 runs per 64 rows; a literal's code
    is its F-bucket), so it can be rebuilt exactly.
  - Screen (8 lanes, VM L2-resident): F3 (free 3 B) +0.13-0.19 ns/hop; C3 1.54-1.69×, +0.37-0.61; F2 +0.14-0.22;
    C2 2.28-2.30×, +0.82-0.85.
  - Free footprint gain: 0.065-0.083 ns/hop at one worker, about 0.21 at ten (generous). The rebuild costs +0.16-0.26 i9
    ns. Best net about 0.5% of wall, ≈1.8 ms x1 (`README.md:109-131`).

  Binding **CHAIN + BOOK + SPILL**: the `lea` for 3·u sits on the dependent chain, 3 in 64 loads cross a line, and a
  per-lane source row adds 12 live registers at 12 lanes. Rescue: a chase that keeps the source row per lane for free,
  a consumer that reads codes in row order, or a measured i9 free oracle showing a 3-byte stride gaining ≥15% of chase
  time. AVX-512BW fixes the wiring-side RMW but not the rebuild.

Group verdict: wiring is 3.8% of the call. Every wiring-internal mechanism here is below the bar even free, and the
wiring-side contraction (L249) is capped near 10.1 ms x1 free and ≈4 ms paid. The large items (L276) die on construction.

## 6. Chase / tour (chase 42.6 ms x1, 12.1%), including alternative inversions that replace construction + chase [INV]

- **L241 ground-up-decoder--destination-first-run-space-tour.** STOP. Destination-first decoding by LF counters, where
  every run's image comes free from MTF decoding, followed by a move-structure tour over run space with no constructor.
  The tour has n steps, so the 183.1 M thick-row visits that induction composes become hops: 122.7 ms at the 8-lane
  L1-hit price (0.67 ns) and 243.6 ms at L2 prices, against 69.2 ms deleted (pass-1 strips 9.1 + induction 47.2 +
  wiring 12.8). That is 1.77× and 3.52×. Break-even needs under 0.38 ns a hop, below the 0.51 ns/row port-6 floor. Fan-in
  on 16 blocks: 5.7-6.8% of output intervals hold ≥2 input run starts, 0.2-0.7% hold ≥4, maximum 887-6,376
  (`docs/journal/2026-12-22-ground-up-decoder.md:54-61`). Binding **CHAIN / visit count**: per-row hops replace the
  composition. Rescue: none under scalar chase pricing.
- **L242 ground-up-decoder--anchor-first-lanes.** STOP. Lane boundaries come from an F bucket (K = 286-410 lanes at count
  ≈300, 793-3,086 with the best byte). Lane content is walked independently and lane order is learned last from the
  anchor permutation. Exact on tiny blocks; one cycle on 16/16 real blocks. Periodic blocks give fixed points (keep the
  origin's cycle and repeat it). Lanes are imbalanced when the byte is chosen by count (longest 5-24% of the block), and
  newline is usable in 1 of 9 blocks. The whole prize is the chase's headroom to an all-L1 hop: 26.57 M × (1.33 - 0.67) =
  **17.5 ms, 7.3%** of the 241.7 ms ledger (≈17.5 ms x1), on 456 KB of links that cannot be L1-resident. Production
  anchors already cost under 0.04 ms, and lanes are register-bound (12-16 die on spill; 12 now ship), not anchor-bound
  (`:63-69`). Binding **MEM (L2 hop latency)**. Rescue: a chase kernel at the L1 hop price on 456 KB of links. The one
  untested experiment is 8 lanes with software prefetch to L1, on the i9. Otherwise, a consumer that wants balanced
  independent segments (a second worker per block, a verifier, a CRC combiner).
- **L248 permutation-product-discovery--gap-unimodular.** STOP. Solve the cut LF gap system (x[i]-x[T(i)] = w[i], reduced
  to k representative equations over gap IDs, A unimodular) for absolute positions, replacing construction *and* chase
  by placement. Wikidata x4: explicit 4 B coefficients force ≥5.001 TB of reads (16,010 CPU-ms optimistic). Single-vector
  Krylov with 4 B gap IDs needs ≥128 applications on 233/233 blocks (F2 parity rank 129 everywhere), ≥429 GB of reads
  (1,374.8 CPU-ms optimistic). The credit is the entire 10t_direct pass1-through-spelling CPU, 1,049.434 ms x4
  (`frontier/atlas/products/2026-12-23-gap-unimodular.md:150-177`). Binding **MEM (compulsory operator reads)**. Rescue:
  a different basis or operator, e.g. a run-factored operator that applies A without revisiting every interior gap.
  Break-even at 128 steps is 3.053 B per original gap per step, before any other cost.
- **L271 decoder-composition--chase-lane-drain.** STOP. 26.8% of lane-steps are idle on training Wikidata Open blocks
  (28.3% held out, 28.7% on 122 distinct blocks; the model L(H_L-1)/N + QN/2m gives 27.6%). Raising anchors from 96 to
  144-384 cuts idleness to 20-12%, but each extra anchor costs about 270 cycles in `Program::record` (220 with a vector
  sentinel search, no divide and whole-quantum copies), and emit got 2-5% slower. Record+emit is 1.018, 1.053 and 1.062
  at 192, 288 and 384; the best cheap-close arm is 0.995 (control repeat 1.005) against a frozen 0.97. Free anchors would
  save ≤3.0% of record+emit and **1.3% of the fresh call (≈4.6 ms x1)** (`research/composition-probes/chase-lane-drain/README.md:94-110`).
  Binding **BOOK (per-segment cost)**. Rescue: fill idle lanes without new segments. Any wider chase should be priced
  with its drain.
- **L275 decoder-composition--chase-prefetch-under-spelling.** STOP. 12-32 memory-held chase lanes of block k+1 are stepped
  with software prefetch between groups of block k's codes. Tapes and bytes are equal on 76 captured blocks. With links
  where they naturally lie, the best arm is 1.140-1.203 (16 lanes); with every link forced out of L2, 0.767-0.793 (24-32
  lanes). The rule needed 1.02 and 0.90. Lane state in memory, a prefetch a hop and leaving the spelling loop cost
  0.4-0.7 ns a hop on the VM, so break-even is about 1.9 ns a hop beyond L2-resident. The i9's whole chase is about
  **0.98 ns a hop** (152.3 ms CPU less 4.8 ms wall over 106.27 M hops) (`.../chase-prefetch-under-spelling/README.md:30-38`).
  Binding **BOOK**: there is not enough latency left to hide. This also bounds wider chases that keep lane state in
  memory.
- **L283 explore--synth-operation-holes twin-copies** (`Links -> Output`). STOP. Copy a visit run from the strand on the
  adjacent rank while every step stays twin (one word, consecutive links); the tour state is the source rank ±1. Exact
  on 233/233 (every copy asserted), but twins leave 0.760 of link reads and 0.744 of spellings with the 12 lanes
  (0.712/0.693 by text order). 16.5 M of the 26.6 M adjacent rank pairs break, against only 0.83 M bands.
  - The frozen pricing passed it at 18.99 ms on 10t_direct (bar 10.58), but omitted per-visit bookkeeping (rank log,
    scatter, neighbour probes).
  - The frozen screen of exactly that work, with no copies, runs **3.213× [3.160, 3.328]** the plain 12-lane chase
    (540.0 vs 167.6 ms a pass): 71.7 ms projected against 17.6 allowed. Callgrind: 2.79× instructions, 2.04× conditional
    mispredicts.
  - The LZ77 oracle (42.5 B a phrase against 7.89 B a visit) would be worth 96.2 ms net if free, but needs ranks at
    phrase ends, which are the chase's own output (`synth-operation-holes/README.md:80-139`).

  Binding **BOOK + MISP + COVER**. Rescue: a construction that produces ranks at phrase ends without the chase and costs
  under 85.7 ms, with output, first touch and CRC already charged. It must be sublinear in m or fused into the
  constructor (prior records packed-pair-walk-l3 and word-capped-labelled-doubling).

Group verdict: chase-internal mechanisms here (L271, L275, L277, L242) are below the bar or physically blocked by L2
latency. The two alternative inversions (L241, L248) lose on visit count or operator reads. The largest open prize in
the slice is the `Links -> Output` copy route, but only as an oracle that needs phrase-end state.

## 7. Spelling / words / dictionary (spell + check 127.8 ms x1, of which first touch 41.3, CRC 10.1, stores 3.6) [INV]

- **L195 zero-outq-transfer** (#3485 U3_full M2b+M3b+M3e plus the transfer/ audit on v0.5.33 `Program::spell`; arm_l is a
  safe inline LONG copy, arm_ls adds SelfDesc16 slot[15]). STOP before any i9 run. Both arms keep `#![forbid(unsafe_code)]`
  and pass exactness. Callgrind on Wikidata x1, W=1: stock 2,821.40 M Ir (13.4545 Ir/B) default and 2,888.18 M jcc32.
  arm_l removes 1.708 M `memcpy@PLT` calls (-36.60 M memcpy Ir), but SSE2 16 B movdqu loses to glibc's IFUNC
  `__memcpy_avx_unaligned_erms` on the 99.8 B mean LONG word: Ir +0.78%/+1.08%, Bcm +866 K/+768 K. arm_ls recovers 18.67 M
  spell Ir yet nets +0.24% Ir. In paired VM runs every cell regresses (e.g. arm_l jcc32 W4 API 1.0418, arm_ls default W4
  CPU 1.0469). The whole LONG memcpy is only 1.30% of Ir. Binding **SHARE + MISP**. Superseded: the in-loop PB6 copy
  later shipped (L226/L244).
- **L210 hot-loop-chain-spelling P1/P2** (GPR u128-shifted low). KILL. Exact 233/233 (209.69 MB). P1 (safe)
  1.2974/1.3631: 493 insns, 136 B frame, 83 rsp refs. P2 (B5-unsafe) 1.0668/1.1884: 340 insns, 46 rsp refs.
  Binding **SPILL**.
- **L211 P3/P4/P5, T3/T4** (pshufb XMM-resident low inside the 16-code `while mask!=0` loop). KILL. They remove 4.56 M
  partial STLF stalls and 3.30 M stack stores but fail the ≤0.92 bar in 32B builds: P3 0.8995/0.9595, P4 0.9040/0.9657,
  P5 0.9002/0.9524 vs P0; T3 0.9514/0.9600, T4 0.9580/0.9855 vs T0. They are pinned near 83 ms by unpredictable 1-8
  trip-count mispredicts and a 6-cycle tzcnt/blsr serial chain. Binding **MISP + CHAIN + LAYOUT**. Subsumed by P6/T5
  (74.5-75.1 ms), the #3721 keepers.
- **L212 T2** (4×-unrolled in-loop LONG speller). KILL. Unrolling with (l0, l1, l2, l3) & 0x80 doubled the LONG hit rate
  per iteration (about 23% vs 10.86%) and inflated spills (662 insns, 168 B frame, 142 rsp refs): 1.0503/1.0432 vs T0.
  Binding **MISP + SPILL**.
- **L213 T1/T6** (SSE2 2× in-loop LONG speller). KILL. T1 0.8892/0.9336 and T6 0.9552/0.9427 vs T0. SSE2's 16 B a cycle
  LONG copy misses the 32B-build bar. Subsumed by T5 (AVX2 32B/64B LONG copy, 0.8550/0.8831). Binding **LAYOUT + copy width**.
- **L226 branch-misprediction PB2-PB4/TB2-TB4** (two-pass page-batched branchless dispatch). KILL. Exact on 26,567,581
  codes. They remove every inline-vs-LONG branch through XMM movq length extraction and L1 stack buffering, but
  regress: PB2 1.3405/1.2864 vs P6, PB3 1.2963/1.2818, PB4 1.9542/1.9326, TB2-TB4 1.2936-2.0251 vs T5. The 3-cycle
  cross-domain movq and the per-code stack stores sit on the serial dst_p chain for all 93.57% of short codes, which
  dwarfs the 1.71 M LONG mispredicts saved. Binding **CHAIN + MEM**. Subsumed by PB6/PB8 (0.942-0.948 default,
  0.909-0.912 jcc32 vs P6, -22.9% Bcm). PB6 is the shipped `spell_codes_fast` in-loop copy (`docs/journal/2026-12-22-long-visit-residual.md:52-53`).
- **L244 long-visit-residual--control-flow-ceiling** (VM, production `spell_program_page`). STOP. A LONG visit costs
  15.7-17.1 short codes, not the 27 of the pre-P6 fit.
  - Shares of the visit: 0.30-0.35 is a 58-instruction floor; 0.65-0.70 is control flow from two overlapping mispredict
    sources (entry 0.20 and length class 0.19 alone, 0.65 together); copy bytes 0.04 (100 B ≈ 0.6 ns); tape 0.01-0.05
    warm (+0.39 cold). CRC is a constant 0.043 ns/B.
  - Free removal of all control flow is worth ≤4.8-7.2% warm and 3.2-4.7% fresh; PB6 already took about a quarter.
  - First touch: 0.22 ns/B at one thread, and 54% of the stage (19.6 of 36.6 ms) at four threads on one mapping. About
    21 ns of first touch per 100 B visit exceeds the ~9 ns of control (`:27-41, 94-108, 145-157`).

  Binding **MISP, then FT on the fresh route**. Superseded by L257.
- **L245 long-visit-residual--uniform-64-one-pass-dispatch.** KILL. Copy 64 B per code from an (offset, length) table, with
  no LONG test and an extension loop for len>64 (2.5% of codes). Exact 233/233. Warm it is equal: one thread -0.9% to
  +1.2%; four threads +6.6%, +8.1%, -5.2%. Fresh at one thread it is -8.6% to -9.1% (order-balanced; an unbalanced run
  showed -14%, of which 3.5 ms was page-recycle order). Fresh at four threads writing one mapping, the decode_parallel
  shape: +1.3, +1.3, -1.3 ms. Binding **XFER (FT)**: the one-thread fresh effect is unexplained and does not transfer
  (`:110-126`). Rescue: none. One-thread fresh results must not be carried to the public route.
- **L257 long-visit-residual--visit-kernel-ceiling** (registered i9 PMU split, 0.5.35, 918 counted runs). STOP.
  - One LONG visit costs 46.8 cycles = 8.5-8.8 ns = 15.1-15.7 short codes: floor 19.4 cycles (57.6 instr at IPC 2.96),
    ordering 20.5 (0.83 extra mispredicts at ~25 cycles each), bytes 6.9 cycles (2.9 on distinct chunks). L2 misses
    0.079 a visit.
  - The cost map's 14.1 ns is a regression coefficient from the pre-P6 pin, not a kernel price.
  - All visit work on x4 is 6,832,204 visits ≈ 5.9-6.0 ms wall = **4.1-4.2% of the fresh call (≈14.5-14.8 ms x1)**.
    Control flow alone is 1.8-2.0% (≈6.3-7.1 ms x1).
  - The scorer printed EXPLANATION_REJECTED (P1, P4 and P5 missed).
  - First touch is 3,940-4,080 cycles a page (118-121 ms kernel + 34-35 ms user CPU on 204,785 pages), 10.6-10.9% of
    the fresh call: five times the control-flow ceiling (`:269-363`).

  Binding **SHARE + FT**. Rescue: "change what the kernel does per page, not per visit, or remove the visits (the 6.43%
  of codes that carry 81% of the bytes) rather than speed them."

Group verdict: per-visit kernel work is ≤14.8 ms x1 in total, and its controllable part is ≤7.1 ms. Only removing LONG
visits (a representation change) clears the bar, and only by about 4 ms. The 41.3 ms first-touch floor dominates
spelling's fresh cost.

## 8. Settle: RLE1 / CRC (CRC 10.1 ms x1, inside spell + check)

L204-L209 share one setup: copied-kernel screens of the fused AVX2 RLE1 + PCLMULQDQ settle and the update kernels,
22,406/22,406 settle calls exact on 233 Open x4 blocks, both builds. Settle is 3.9% of decode CPU (VM, decode_parallel
4T), and the production bar was 1.0% (the i9 one-thread noise floor). Ratios are settle-step paired, default/JCC-32B.

- **L204 V1** (256-bit per-lane vpshufb reversal, 4→2 shuffles per 64 B). STOP. llvm-mca RThroughput 14.0→13.0 (p5
  14→12), measured 0.9884/0.9852 against a 0.95 step bar. Binding **MODEL + SHARE**: the port relief does not convert.
- **L205 V3 = V1 + clmul lane finish.** STOP. 0.9045 (0.842-1.014)/0.9020. It fails the paired-max <1.00 rule and adds
  nothing over V2. **NOISE + SHARE**.
- **L206 V2** (lanes reduced by clmul folds x^384/x^256/x^128, remainder folded 16 B at a time, one 16-byte table step).
  STOP. Step 0.9047/0.9078; about 70 ns (160 cycles) saved per 8 KiB settle call, about 0.37% of a whole decode (≈1.3 ms
  x1). On text_x4 64 KiB tiles it is 1.004/1.005, because the finish is amortised. **SHARE**.
- **L207 V6 = V2 + prefix reuse** (the fused kernel returns the CRC register of bytes [0, 64b) on a quartet hit). STOP. The
  best SSE arm: 0.8852/0.8823; reuse adds about 104 ns per hit call (15.1% of calls). About 0.45% of a whole decode
  (≈1.6 ms x1). Not ported, but "the first port to try if settlement's share grows". **SHARE**.
- **L208 V4 = V1+V2+prefix reuse.** STOP. 0.8853/0.8835, equal to V6. **SHARE**.
- **L209 V5** (VPCLMULQDQ ymm fused kernels, p5 14→6 per 64 B, + V2 finish + prefix reuse). STOP. 0.7858/0.7863; text CRC
  0.911/0.892; about 0.83% of a whole decode (≈2.9 ms x1). The i9-10900K (Comet Lake) lacks VPCLMULQDQ. Binding
  **ISA + SHARE**. Remains a lead for Ice Lake+/Zen 3+.
- **L243 ground-up-decoder--one-computation-inverse-rle1-crc** [INV: fused into the tour step]. STOP. RLE1 expansion and
  CRC fold into the tour step with a closed form per run. Settle is 19.9 ms of the 241.7 ms ledger; the CRC-only floor is
  12.7 ms (0.0608 ns/B at ten threads); so the prize is **7.2 ms (3.0%) ≈ 7.2 ms x1**. RLE1 has 12,026 runs in 209.7 MB,
  so the fold removes work from 0.1% of bytes. Binding **COVER + SHARE**. The per-piece CRC combine (#3872) is separate,
  at ≈8.3 ms.
- **L253 single-thread-fused-settle alone.** STOP. VM, exact on 7 corpora, 9,000 mutants and 325 library tests. Wikidata
  one-thread paired 1.0083/0.9958 against a 0.97 stop. Appending finished bytes alone costs 90 of the 102 ms priced as
  RLE1+CRC, mostly first-touch faults (about 52,000 a decode; `docs/journal/2026-12-22-output-memory-is-the-lever.md:11-36`).
  Binding **FT**. Rescue: pair it with output provisioning. One MADV_POPULATE_WRITE a block gives 0.923/0.931, and reused
  memory 0.797/0.807 (exploratory, one thread).
- **L272 decoder-composition--crc-sparse-frobenius-fold.** STOP. The CRC folds by XORs of aligned 32-byte words at five
  fixed distances: P divides m(x) = x^300+x^155+x^117+x^89+1, and m(x^256) = m(x)^256, using a 9,600 B ring. Exact on
  24,000 cases. On bytes in cache it takes 0.66-0.87 of the shipped fold, but on the direct route's freshly written
  32 KiB tiles 1.089/1.059 against a frozen 0.75 (six-term 1.278/1.219). The Skylake port model (0.078 vs 0.188
  cycles/B) bounds the i9 at 1.4% of a fresh x4 call with a free ring (≈4.9 ms x1). Binding **MEM + SHARE**: the 9.6 KB
  ring beside the tile is read four times for each output read (not isolated). Rescue: a target spending >4% in CRC with
  a slow multiplier or a larger L1. Zen (0.094 vs 0.261 modelled) is unmeasured.
- **L284 decoder-composition--seq-rank-settle X** (swap the spent reader allocation before rank eligibility;
  calling-thread `BzReader`). STOP. X/B on x1 is 0.945/0.945, but the aligned upper bound is 1.043. On onebyte neither
  block queues, yet X/B is 1.325/1.246 against a 1.015 allowance: two expanded allocations cost about 31 MiB and 8,103
  minor faults. Binding **FT/MEM (allocation ownership)**. The reader-owned direct block removes the exchange, and its
  lazy version gains 8.6%/8.4% on x1 (alive, one guard miss). One-thread reader, not the campaign route.
- **L285 decoder-composition--seq-rank-settle with the c92ce3b1 producer on small blocks** (level-2 recompression).
  STOP. P/B 1.205/1.196. Of 1,021 attempts, 470 exhaust queue chunks, 188 lack room to start the flat tape and 327 fill
  it; only 36 settle (`SMALL_RESULTS.md:55-75`). Writer 3e28f5db settles 993 and runs at 0.874/0.890 of stock, but the
  x1 upper bounds (1.002/1.028) miss. Binding **CONSTR (capacity refusals and replay)**. One-thread reader.

Group verdict: CRC plus RLE1 kernels are ≤5 ms x1 even free. The whole CRC (10.1 ms x1) is below the bar, so settle can
only matter as part of a fused change that also removes another stage's work.

## 9. Output memory / first touch / placement (first touch 41.3 ms x1 on `direct`)

- **L194 worker-resident-decode** (per-worker reused arena + in-worker in-order consumer, against the shipped
  `StreamDecoder` lent API; i9, ten workers, Wikidata x4, hash and newline index). STOP. Frozen KEEP against
  decode-then-consume (hash 0.5822/0.5759, nl 0.6357/0.6436), but against lent at ten workers 1.0172/1.0143 (hash) and
  1.0149/1.0216 (nl), all twelve reps above 1. The whole gain is the absent whole-output destination (faults 219 k→7 k a
  call, IMC 4.5-5.6→1.1-1.3 B/B), which lent already has. The arena costs 0.6-2% and raises IMC to 2.4-2.6 B/B. Binding
  **FT** (the mechanism duplicated lent). Open item (`research/explorations/worker-resident-decode/i9/READBACK.md:95-115`):
  with no destination, throughput is 0.73/3.84/5.71/5.63 GB/s at 1/4/7/10 workers, and CPU per call is flat from 7 to 10
  workers (1,022→1,039 ms). **The plateau past 7 workers is neither first touch nor DRAM bandwidth**, and its cause is
  unnamed (follow-up `worker-resident-decode-followup`; 18 Dec, pre-0.5.35).
- **L197 whole-output-provisioning (a)** (unconditional MADV_HUGEPAGE on the fixed-capacity destination; default
  MAP_HUGETLB). STOP. Faults -96.4% (211 k→7.5 k), but api_s 1.954× [1.388, 2.753] default and 1.625× JCC on x4 (sys_s
  403→5,315 ms) and 1.110×/1.201× on text-x4, from synchronous THP direct compaction. MAP_HUGETLB returns ENOMEM when
  HugePages_Free==0. Binding **FT + FRAG**. Rescue: allocator-only `glibc.malloc.hugetlb=1` on the bare-metal 128 GB i9
  (#3478/#3703). Evidence path note: the cited `research/whole-output-provisioning/README.md` does not exist at this
  commit; only `r2/`-`r5/` subdirectories exist.
- **L198 whole-output-provisioning (b)** (helper-thread prefaulting B2/B3; upfront parallel MADV_POPULATE_WRITE B4). STOP.
  B2/B3 lose on x4 (W=4: 1.013-1.227×), raise sys_s 13-66% through VMA-lock contention and cold prefaulted pages, add
  166-170 MiB VmPeak, and B2 aborts under a 384 MiB RLIMIT_AS. B4 over-faults 30 k unused pages (+117.6 MiB HWM) and
  regresses 1.138×/1.190×. Binding **FT + MEM**. Its survivor (worker-side gated MPW, B1) became the i9 arms L255/L256.
- **L254 explore--first-call-output-memory K2_tile_nt_stream** (64 KiB hot tile + aligned AVX2 NT stream + sfence). STOP.
  First call on x4 1.1020 default and 1.1523 jcc32; distinct-1200 1.0533/1.0246. Unmapped fresh pages pay #PF, a WC stall
  and an extra tile copy. On a reused buffer 1.0404/1.0269: +65-76 ms of user tile copy against the VM's 12 ms RFO saving.
  Binding **FT + MEM (extra copy)**. Rescue: zero-extra-copy NT emission, or bare-metal i9 at 10T (a 30 ms RFO-vs-NT gap).
- **L255 direct-prefault-block** (one MADV_POPULATE_WRITE per ~880 KiB block; i9, 10T, 0.5.35 source). STOP, SLOWER. x4
  1.0373 [1.0181, 1.0568] (136.5→142.8 ms), distinct 1.0289; aligned 1.0388/1.0226. System CPU fell 11/27 ms, user CPU
  rose and total CPU was flat. The cause was not measured. `docs/journal/2026-12-22-fresh-output-matched.md` §10 offers
  two candidates: the request zeroes 880 KiB, more than the 256 KiB L2, so the copy misses on lines that first touch
  would have left warm; and the request takes the mmap lock. All system time is 238 ms CPU, ≈24 ms of the 136.5 ms call.
  Binding **FT + MEM**.
- **L256 direct-prefault-128k** (i9). STOP. x4 0.9911 [0.9701, 1.0126], distinct 1.0103 [1.0012, 1.0194]; aligned
  1.0060/1.0007. System CPU fell 33/46 ms while user CPU rose 11/33 ms, and the VM's 0.93-0.94 did not transfer. Binding
  **FT + MOVE**. Huge pages and reused buffers are not ruled out.
- **L260 contended-first-touch--fresh-output-first-touch** (registered i9 measurement). STOP, no mechanism. At ten workers
  and the decoder's pace, the excess over the single-worker price is E = -0.5 ms (2.4-3.2 ms with spin removed), and
  separate mappings change F by 0.8 ms. First touch on the critical path is **12.5 ms (8.7% of the fresh call)**, and
  **17.3 ms (12.1%)** with the call's scratch and other kernel work, which is ≈41.6 ms x1 and matches the campaign's
  41.3 ms floor. The "twice the single-thread price" of #3895 is mostly accounting. Unpaced, pre-populated output is
  slower than fresh (52.3 vs 33.2 ms: DRAM ceiling, read-for-ownership). Binding **FT (a floor)**. Rescue: not fetching
  fresh pages at all (the reuse lane, an API question).
- **L264 output-page-install--tile-uffd-copy** (spell+CRC in a page-congruent 32 KiB tile, then UFFDIO_COPY of whole
  pages; VM, 4 workers). STOP. x4 0.953 [0.915, 0.993], distinct 1.007 [0.968, 1.047], against a rule of an interval
  wholly below 0.97 on both. Tiles of 32-1,024 KiB give 0.990-1.017. Faults fall 97% but system CPU only 21-50 ms of
  about 400: copying a page in costs about what zeroing it did, and allocation, accounting and mapping remain. Binding
  **FT (per-page kernel work beyond faults)**.
- **L266 output-page-install--settle-then-install** (settle each block into its own buffer with retained ranks and the
  fused settle, then install pages). STOP. x4 0.933 [0.889, 0.979] and distinct 0.933 [0.888, 0.980]: a resolved gain
  that misses the rule. Without the install the route is 1.027/0.995 on the VM and about 5% slower on the i9 (0.5.35
  gate b), whose 256 KiB L2 cannot hold the 900 KB buffer. Binding **MEM (L2) + FT**. Retained ranks combined with the
  retained tape are not closed.
- **L273 owned-huge-first-touch R/G** (2 MiB pages, one first-toucher an extent). STOP. R passes the speed rule (x4 0.875,
  distinct 0.927; aligned 0.893/0.920) but fails the fragmented-memory gate (limits 1.05 and 1.25): R 1.159, slowest
  1.53; G 1.104, slowest 1.39. Binding **FRAG**.
- **L274 owned-huge-first-touch A** (admitted by free 2 MiB blocks in buddyinfo, plus a reactive guard). STOP. Passes
  fragmentation (1.023, slowest 1.09) but A/R is 1.055 [0.994, 1.120] against 0.98-1.02, and A/P 0.944/0.987 misses the
  default rule. The guard gave up in 59 of 64 admitted calls. Binding **FRAG + NOISE**. Admission without a guard was not
  timed.
- **L278 decoder-composition--chunk-congruent-placement** (place each block at its 900,000-byte chunk offset, spell at
  once and drop run metadata, dictionary edit and deferral; rescues: build in the output pages, or a separate page
  tape). STOP. With every place given free: 0.990 [0.947, 1.036] on wikidata.bz2, and 0.972 [0.950, 0.995] and 1.002 on
  held-out c03/c07. Metadata and edit are 4.2% of block time, but the run check in the CRC that replaces them costs 2.9%.
  Built in the output pages: 0.975, 0.971, 1.000. Separate tape: 1.014. Binding **MOVE + COVER**. Rescue: the i9's
  smaller caches, where building in the output pages would save about 7,450 simulated LLC misses a block (#3936).
- **L280 calling-thread-scratch-zeroing** (one-thread route). STOP. Zero-fill falls 170→0.9 MB on x1, wall 0.9872
  [0.9860, 0.9885]; held-out 1.0024 and 0.9957 against rules of <0.98 and <1. The buffer is warm (about 45 GB/s), and
  Callgrind counts each `rep stosb` byte, so instruction counts overstate it. Binding **SHARE + MODEL**.

Group verdict: first touch is a measured floor of 12.5-17.3 ms wall (≈30-41.6 ms x1). Every in-library provisioning
trick in the slice either moves cost from system to user time on the i9 (L255, L256), fails fragmentation (L273, L274)
or fails the rule on the VM (L264, L266). The campaign is right to charge it as a floor.

## 10. Scheduling / threads / parallel

- **L259 decoder-composition--epoch-edge-scratch-ownership** (each worker releases its scratch inside the epoch). STOP. A
  free release (oracle) is 1.005 [0.991, 1.020] on x4 and 0.998 on x1; the candidate is 1.006/1.002. Join-to-return fell
  0.56-1.28→0.02 ms, but the cost moved into the epoch's tail. A replay of traced block times bounds any reordering of
  whole blocks at the pool's idle share: **0.7% x4 (≈2.5 ms x1)**, 0.5% distinct, 1.8% x1 at ten workers. Binding
  **MOVE + SHARE**.
- **L262 local-finish-schedule T** (worker-owned teardown before the join). STOP. Text first call 1.007 [0.984, 1.031];
  on 4 KiB pages 1.004; x1 1.001/1.012. Serial time after the join fell 1.24→0.22 ms, but CPU rose 2-3% and the call did
  not shorten. The i9 archive puts all serial and idle time at 4.2 of 136.5 ms on x4. Binding **MOVE + SHARE**.
- **L263 local-finish-schedule E/O** (edited_length published before the chase, own-worker finish; and the oracle with
  every length given). null. Early length 0.987 [0.958, 1.019] x4, 1.001 distinct; oracle 0.969 [0.938, 1.001] and
  1.004; A/A 0.993/1.005. Cross-worker finishes fall 290→122 (early) and to 0 (oracle) of 932. Effects under about 3-6%
  are unresolved, and the i9's 20 MiB L3 is not represented. Binding **NOISE**.

Group verdict: whole-block scheduling has ≤0.7% idle on x4. Nothing here is material.

## 11. Fallback routes

- **L261 shared-cache-residual: Open admission cap at ≥0.33 n retained rows with build-once.** STOP (0.30 n undecided).
  Adding held-out blocks from 0.30 to 0.33 n gives median 0.976 and worst 1.47 of shipped; 0.36 and 0.40 are worse
  (1.05, 1.22). 0.30 n with build-once passes every per-block condition (median 0.641, worst 0.831) but failed a
  corpus-total rule on noise. Context (`research/composition-probes/shared-cache-residual/README.md:8-58`): 32 of 3,532
  distinct full blocks (1.2%) are refused and walk the fallback at 2-3× Open's cost. **x1/x4 has none**: 233/233 take
  Open. Binding **CONSTR**: Open costs more than the fallback on the densest blocks, and retained rows do not predict
  the outcome. The 0.30 cap and build-once go forward under the card `open-build-once`
  (`frontier/deltas/2026-12-23-one-construction-a-block.md`). Note for held-out timing: in the cache model the chase on
  distinct blocks misses 4.4× as often (123,000 vs 28,000 L2-sized read misses a block). At the L3 hop price that is
  about 400 of the 890 ms of extra user CPU on 1,200 distinct blocks (arithmetic, not measurement; left open).
- **L267 decoder-composition--difficult-block-fallback.** STOP, budget bound. Exact counts on 288 windows over a whole
  dump (9,849 full blocks): 0 over the 0.27 n cap (95% upper 0.030% of blocks) and 12 captures declined. Off-program
  work is 0.25% of one-core block time, ≤0.4%. Binding **COVER + SHARE**. English Wikipedia (fallback 99% of block time)
  is not closed.
- **L268 decoder-composition--enwiki-fallback-route** [INV]. STOP. Fold up to seven common letters' successors into the
  backward table's 32-bit entry so one walk step emits two symbols. Exact on 12 enwiki windows (97.2 MB): 1.255-1.275,
  whole call 1.12-1.19, against <0.95. Steps fell as predicted (0.715 a row), but the fold pass costs 1.1 ns/B against
  0.35 predicted, and the walk with its join is only 5-9% shorter. With the fold pass free the inversion would still be
  0.93-0.95. Binding **CONSTR**.
- **L269 capture-refusal-reuses-construction--raise-hit-limit** [INV]. STOP. Capture blocks with more than 4,096 RLE1
  counts as programs (limit 65,535) instead of walking the refused construction. 10 of 15 are captured, but planning
  takes 0.93/0.82 of shipped against 0.83/0.77 for walking the construction already built; whole call 1.03/1.08 against
  0.96/1.01. Interval search, sort and guards on thousands of counts cost more than the walk they save. Binding
  **CONSTR**. Rescue: a cheaper count locator.
- **L281 decoder-composition--front-written-rank-table** [INV: fallback inversion's table]. SMALL GAIN, not put forward.
  The MTF front writes the fallback table itself, with no run records and no fill. enwiki whole call 0.934 [0.893,
  0.976] at one worker and 0.978 [0.948, 1.009] at four, against a rule needing both intervals below 0.97. Front and fill
  fall to 0.72-0.79 while the walk rises 0-6%. Wikidata takes no such block. Binding **SHARE + MOVE**.

Group verdict: none of these touches Wikidata x4 (no refused blocks). On held-out distinct blocks the refused-block
fallback is about 1.5% of one-core block time.

## 12. Other

- **L193 model-calibration, the L3 correction.** NOT CALIBRATED. A loaded L3 latency (closed-queue MVA, K = 2.72) was
  charged through the latency projector's replay. K = 2.72 reproduces 0.5.1's sign (1.088/1.049 vs measured
  1.104/1.289) but puts the ten-worker walk at 651.9 µs against 404.2 (1.61×). K = 1 and rate-matched curves fix the walk
  (0.94, 1.02) and lose the sign (0.90, 0.91). Both kernels put about 75-95 requests in flight, yet the walk may take
  ≤23% of the replay's loaded-latency charge while the lazy kernel needs ≥52-72%: the missing term is exposure, not the
  axis. Binding **MODEL**. Implication: do not price chase or walk changes through the loaded-latency replay. Settlement
  as a computed stage (W1 1.04, W10 0.98) and the spill price F = 0.131 stand.

---

## Pricing corrections found while reading the evidence

These are forecast-vs-measurement errors the climb should not repeat:

1. **Isolated kernel time is not decode cost** (L237). A 25-29% isolated elimination cut bought <0.8% of wall. The
   cause was the compiler-emitted `memset` in `node()` (+62% elim_construct), fixed by V6b (`cost-map.md:144`).
2. **14.1 ns per LONG visit is a regression coefficient.** The i9 kernel price is 8.5-8.8 ns (L257). The ground-up ledger
   (L241-L243) and earlier LONG budgets used 14.1.
3. **The Huffman run-boundary price** was fitted at 43-59 ns (L234), then 12-24 ns (L279); measured directly it is about
   30 ns, 14-19% of Wikidata Huffman time (reconciled journal, 24 Dec).
4. **17 ns per wiring band is a pre-branchless fit.** Measured on the shipped kernel it is 3.5-8 ns (L251). Wiring is
   ≈0.294 ns/row at S\*, not 0.453 (psi §7.1).
5. **The MTF list-move share is host-dependent**: 32% of the front on #3704's VM (L196) against 0.4% on Golden Cove
   (L199-L203 journal). The i9 share is unknown.
6. **The unchecked elimination arm** reads 0.999 in the elim-screen (L192) but 0.760× VM and 0.910× i9-kernel in the
   cost-map lineage-check (`cost-map.md:142`). Different harnesses; reconcile before reuse.
7. **Static-model gains that never appeared on silicon:** llvm-mca 32.6→29.7 cycles (L230), RThroughput 14→13 (L204),
   -17% modelled port-5 (L201, untested), and the projector's -5.75% for I1, which was 0 (L192).
8. **VM or one-thread gains that did not transfer:** L245 (one-thread fresh -9% → four-thread null), L255/L256 (VM
   0.93-0.94 → i9 1.037/0.991), L266 (VM gain; i9 L2 too small), L238 (local wire 0.63× → full decode 1.003).
9. **Ceilings in the wrong units or over the wrong stages:** psi's "17.26 ms" was atlas-ms and counted stages the patch
   cannot save; the real free ceiling was 4.2 ms wall (L249). #4010's frozen twin pricing passed at 18.99 ms but
   omitted per-visit bookkeeping, and the screen measured 71.7 ms (L283). Step counts missed mispredictions in nested
   composition (L282).

## Live lessons: recurring cost mechanisms

1. **Dependent chains set the time; instruction and mispredict counts do not.** Shorten the chain per unit of output.
   Rows: L192 (elimination link chain; -36% Ir → 0.999), L224 (a cmov puts the compare on the chain), L227-L235 (Huffman
   bit-buffer chain at about 7 cycles a lookup), L265 (escaping the lookup chain costs ≥0.38 of production), L226 (the
   dst_p chain in spelling), L211 (tzcnt/blsr chain), L277 (rebuild on the hop chain), L270 (chain-depth floor
   e+max(a,b)), L241 (n hops instead of m).
2. **Branchless conversion turns a control dependence into a data dependence on the critical chain**, which defeats
   speculation over sticky, predictable transitions. Rows: L192 (I3: 45% fewer mispredicts, 46-49% slower), L224
   (BM1-BM6 1.05-1.34×), L226 (branchless dispatch 1.29-2.03×). By contrast, removing branches that sit *off* the chain
   pays only when work is not added (BM8, PB6 kept).
3. **Data-dependent cut positions and lengths are the real cost of irregular structures.** Rows: L282 (nested composition
   2.57× mispredicts), L283 (2.04×), L244/L257 (LONG control flow 0.44-0.70 of a visit, from overlapping entry and
   length-class mispredicts), L235 (a run end is data), L211 (trip counts), L279 (overflow pairs past the root).
4. **Per-visit or per-row bookkeeping costs more than the visits it saves.** Rows: L283 (twin bits, rank log, scatter and
   probes: 3.21× the chase), L239 (R1 visit marker 16.44 local ns against a 1.36 ns budget; V1 probes turn +8.9 ms into
   -3.9 ms), L271 (about 270 cycles an anchor), L275 (memory-held lane state 0.4-0.7 ns a hop against 0.98 total),
   L277 (code rebuild per hop), L249 (classification and patch 0.242 against a 0.382 ns/row saving), L238 (ticket issue
   0.483 against 0.425 allowed), L247 (width-tag writes exceed store savings).
5. **Construction or producer cost exceeds the downstream work deleted.** Rows: L241 (tour hops 1.77-3.52× of the deleted
   constructor), L276 (radix constructor 7×, +1.8 ns/row against 0.489), L248 (operator reads exceed the whole
   pass1-through-spelling budget), L247 (constructor 1.29-1.37×), L282 (1.97×), L258 (flush 1.4-1.8 ms against 0.7-1.3
   saved), L252 (wider entries alone 2.7-3.1 ms), L269 (count search exceeds the walk), L268 (fold pass 1.1 against 0.35
   ns/B), L246 (stores are the cost; an arena-free producer still writes them), L251 and L278 (detection or replacement
   check ≈ saving).
6. **The eligible population is too small.** Rows: L240 (9.15-9.74% of rows), L247 (3.5% of joins), L283 (twins leave 76%
   of link reads; 16.5 M of 26.6 M pairs break), L243 (RLE1 runs touch 0.1% of bytes), L203 (2.6% of literals cross
   words), L252 (3.0% of runs close in one lookup), L196 (98.5% near moves), L267 (refused blocks ≤0.030%), L270
   (≤min(a,b) levels).
7. **Work moves instead of disappearing.** Rows: L234 (run boundary into symbols), L237 (loop win into construction
   memset), L238 (W1 into the seal clock), L202 (RMW into a post-pass), L259/L262 (join wait into the epoch tail; CPU
   +2-3%), L255/L256 (system time into user time), L278 (metadata into the CRC's run check), L281 (front into walk +0-6%).
8. **Out-of-order execution already hides the target.** Rows: L202 (count RMW; removing it outright saves 5.9%), L229
   (refill branches off the chain), L232 (stack traffic costs nothing), L200 and L216 (`cold_path` compiled identically).
9. **Register pressure and the ABI eat small wins**, especially at the 12-lane or 18-uop limit. Rows: L210, L212, L216,
   L218, L222, L228, L233, L277 (12 more live registers at 12 lanes), L202 (frame +960 B).
10. **Layout fragility:** a default-build win often fails JCC-32B. Rows: L222 (0.8917 → 0.9739), L216, L219, L211, L213.
    Two-layout timing (campaign rule 5) is justified.
11. **First touch is a floor no kernel change touches, and in-library provisioning moves or adds cost.** Rows: L244, L253,
    L257 (5× the visit control-flow ceiling), L260 (12.5-17.3 ms wall on the critical path), L197, L198, L254, L255,
    L256, L264, L266, L273, L274, L194 (the absent destination was the whole gain).
12. **Small-share stages cannot carry the bar** (Amdahl): L204-L209 (settle 3.9% of CPU), L236, L214-L223 (Pass 1
    codegen ≤1%), L243, L259, L263, L267, L271, L272, L277, L250, L251, L252.
13. **Closure decay** (psi-closure-decay §2, §7.5; behind L249-L250 and consistent with L241, L248, L282): descents grow
    0.80% (Ψ_m) → 3.3% (Ψ_m²) → 25.6% (Ψ_m⁴), and 27.0% for LF_m. Use at most one composition step, only across
    forward-literal factors, in the forward (pull) direction.
14. **Spelling cost does not scale with code count.** L249: 19.8% fewer codes gave only 4.9% faster spelling. L257: 6.43%
    of codes carry 81% of bytes. Removing codes pays only if the removed codes carry the control flow (LONG) or the
    bytes.
15. **Safe-Rust bodies against an unsafe shipped kernel confound the ratio** (bounds checks not separated): L247, L282,
    L283, L195.

## What this slice closes and leaves open for the climb

**Closed by a paid upper bound under the 10.58 ms x1 bar** (do not refine, per campaign rule 6):
- visit-kernel control flow (≤6.3-7.1)
- chase lane drain (≤4.6)
- chase prefetch and memory-held lanes (negative)
- compact link encodings (≈1.8)
- wiring-internal changes (≤4.6) and band coalescing (≤1.3)
- the literal-pair patch (free ≈10.1, paid ≈4)
- rank-gap literal intervals (≈2.3)
- two-chain suffix-cut batching (≤2.84) and an arena-free strip producer (≈2.2)
- Pass 1 codegen (≤3.5)
- Huffman chain variants (0) and run-end handling (oracle ≈1.1)
- Huffman→MTF handoffs (≈2.3)
- MTF list representation (free ≤≈10.3, host-dependent)
- CRC and RLE1 kernels and folds (≤7.2)
- scheduling and teardown (≤2.5)
- fallback routing on Wikidata x4 (0)

**Open, above the bar only as an unrealised mechanism or an oracle:**
- `Links -> Output` by long copies (L283): oracle 96.2 ms x1 net on 10t_direct. It needs ranks at phrase ends without
  the chase, from a constructor under 85.7 ms that is sublinear in m.
- `Strips -> Bands` (L282): hole budget 39.8 ms (10t_par_fused), for a construction with no data-dependent cuts.
- Removing LONG visits (L257): ≤14.5-14.8 ms x1 including bytes, about 12 ms without the bytes term. The output bytes'
  first touch stays.
- An L1-priced chase (L242): ≤17.5 ms x1, physically blocked by 456 KB of links against a 256 KB L2 unless the encoding
  adds no per-hop work (L277 shows it does).
- A radix-style visit cut (L276): ≈21.4 ms gross, needing a constructor at ≤0.489 ns per original row.
- A run-factored gap operator (L248): break-even 3.053 B per gap per step at 128 steps.
- Unexplained throughput plateau: lent output with no destination stops scaling past 7 workers (5.6-5.7 GB/s; L194, 18
  Dec), not first touch or DRAM. It should be re-checked at 0.5.35, because it bounds the fresh ten-thread call
  independently of inversion cost.

## Not covered

- Rows outside lines 192-285; live claims and holds. No `frontier.py` command was run.
- No census, timing or Lean check was re-run; all numbers are quoted from the rows and their evidence.
- The Huffman harness branch (`2c2f5bb8cd`) is not in the local object store and was not fetched.
- The `research/whole-output-provisioning/README.md` path cited by L197/L198 does not exist (only `r2/`-`r5/`).
- Evidence read only through the row text (no file opened): L193, L196, L197, L198, L204-L209 (beyond the row), L236,
  L254, L256, L259, L260, L262-L264, L266-L268, L273, L274, L278-L281.
- Evidence opened: the journals and READMEs cited inline above, plus `docs/journal/2026-12-19-cost-map.md:120-150`,
  `docs/journal/2026-12-24-huffman-ceilings-reconciled.md:1-40` and
  `frontier/deltas/2026-12-23-{shared-cache-residual,one-construction-a-block}.md`.
- x1 conversions marked ≈ come from rows measured on other bases (one-thread decode, VM workers, warm S\*) and are
  screening figures only.
