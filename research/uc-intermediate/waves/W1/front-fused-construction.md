# W1 / front-fused-construction (inventor)

Angle: since 0.5.38 (#3940, front ranks) the MTF/RLE2 front writes Open's first pass itself. For each maximal L run
it does tzcnt/blsr over a literal bitmap, a 2-XMM MTF update, a bzhi run length, and then one 32 B iota store of 16
ranks into the byte's u16 queue (thin run) or three u32 stores (strip). The question is what intermediate the front
could emit instead, at near-zero marginal cost in its issue-bound loop, that would make the later construction
(arena 9.8, eliminate 18.2-24.6, seal 10.8, wire 20.4 ms x1) cheaper or unnecessary.

Evidence: E0 exact capture counts and E1 deterministic Callgrind, on TRAIN only (x1 ord < 117). HELD was never read.

**Verdict.** The family is a **STOP** as a destination family. Two new invariants (I1, I2) close it from two sides:

- **I1.** The fused front is C-blind: essentially nothing on the F side can be decided before the stream ends.
- **I2.** What the front can decide (the Narrow arena, exactly) costs as many instructions inside the front as in the
  separate pass.

One body survives as a sub-bar composition element: **FWA**, the front-written arena, at net 1.6 [-2.8, 6.8] ms x1.
Of that, ≤ 2.3 ms is attributable to fusion. Three bodies are killed by their own numbers:

- **DQ8**, the compact ThinQ: -6.9 / -10.4.
- **CIE**, elimination co-issued into the next block's front: -0.5 [-4.0, 6.5].
- **EL**, early links behind a count pre-pass: -15.2.

A further sketch, band seeds, carries no information beyond the arena.

---

## 1. Inputs read, and the exact assumptions of the prior closures this angle touches

Read: README.md (rules 1-9), model/MODEL.md (s0-s7 and Corrections), map/open-route.md (s0 pricing facts, s10, s11),
census/base.py and census/bands.py, tools/blocks.py, model/inputs/pic-DECISION.md and pic-map_stops-c.md. Source read:

- `src/runs/ranks.rs` 370-480 (`queue!`, `strip!`, `emit!` macros) and 555-575 (primary mark);
- `src/open/endpoint/out_scratch_flat/retained.rs` (`rank_nodes_from_edges`, `Starts`);
- `src/open/endpoint/out_scratch_flat.rs` 455-560.

Prior rounds read through `git -C /tmp/claude-0/s/999598212557/scratchpad/prior show ph:...` and `kd:...`.

| prior closure | its exact assumptions | what this file changes |
|---|---|---|
| R2 streaming-induction (inversion-discovery R2) + its check | **C (bucket starts) known before Pass 1**, as when Pass 1 ran after MTF had produced the whole L. Online right-end elimination impossible. Bucket-front induction online at +11.6% steps and +23.5% puts. The check left one residual open: "offline fusion of the arena into Pass 1 ... open only at about 1.07x bar", ceiling ~8.6 ms. This needed "fused node creation <= ~5.3 cyc/strip" under the premise "both initial orders are arrival orders ... initial links can therefore be implicit (array order) ... about one packed record store per node (2.39 nodes per strip) plus a cursor store", "pending the single native per-strip measurement" | I1 removes the C-known premise for every online member under #3940. I2 supplies the per-strip measurement in E1 at equal code quality: 137 uops = 34.2 cycles/strip at the 4-wide floor against ≤ 5.3. Implicit initial links do not feed the shipped eliminator, which splices explicit prev/next fields, without a materialisation pass that is the arena again (s3.1) |
| R3 pass1-without-arena | Exact null. A one-sweep F-piece emission is possible **with C known**. Online move pointers impossible | I1: with C unknown, F pieces cannot be emitted from the front at all |
| L246 strip-without-arena-node | An arena-free producer still writes the node data and saves only read-back, unpack and loop headers, ≤ 25% of 11.5 ns ≈ 2.2 ms x1. Binding: "the stores are the cost" | Confirmed from the other side. With the nodes written in the front, fusion-attributable gain ≤ 2.3 ms (FWA) |
| FJ1 (co-issue Huffman + front), check STOP | Ceiling 11.1 [2.6, 16.4], realistic 0.7. Un-lamination; 26 live values against 15 GPRs; swaps 4.0-8.5 uops a literal; the fused body needs 3.96 uops/cycle | CIE re-prices the same issue-width wall for elimination, which has more idle slots (52.8% retiring). It still fails |
| FJ2 two-loop levers; mtf.md | All sub-bar. The MTF move is a 14-slot floor; the front is issue-bound | Every added front uop is charged at the frozen slot price (0.771 ms x1 per slot per literal) |
| INV1 wiring W1 (dst-order DBands) STOP; W2 (aliased Links tail) | W1: ceiling +4.41, realistic -5.61. Costs 3.22, or 9.42 with L3 queue gathers (1.37 lines/band × 1.33 or 4.45 ns). Removal 7.63 ceiling / 3.81 realistic. Rescue needs ThinQ < 128 KB a block (≤ 1.1 B/row) | I3: ThinQ reaches 1.08 B/row as d8, meeting the size condition. The rescued W1 (DQ8-D) still fails on front emission plus decode. The reopen condition is necessary but not sufficient |
| Atlas s6, wiring row | "Links = Q o D^-1 random on one side". Reopen only with ThinQ ≤ 1.1 B/row | Not escaped: the random side is the F side, which I1 places out of the front's reach |
| Atlas s6, right-end elimination order | ≥ d_2 = 1,831,217 compositions; a construction outside model M | CIE keeps the shipped order and only moves where it issues, so this row is not touched |

Pricing facts used (MODEL s1/s2, map s0):

- 4.9 GHz; 1 fused slot a literal = 0.771 ms x1 (15,141,602 literals). Hence 1 slot a thin run = 0.733 ms (14,386,587
  thin runs) and 1 slot a strip = 0.0385 ms (755,021 strips).
- Mispredict 3.65 ns; arena 9.8 (11.54 ns × 755,021 = 8.71); L2 gather 1.33 ns, L3 gather 4.45 ns.
- Traffic credit rule s4; OutQ16 cliff +192 MB x4.

The v0.5.33 TMA of the separate stages (research/cost-map/results/i9-stage-counters.json, 10t_direct):

| stage | retiring | bad speculation | backend | frontend |
|---|---|---|---|---|
| mtf_rle2 | 74.9% | 11.0% | 11.1% | 3.0% |
| induction | 52.8% | 25.1% | 18.9% | 3.2% |

## 2. New invariants (E0 / E1, TRAIN 117 blocks, exact)

### I1. C-finality: the #3940 front is C-blind

**Definition.** For a block, let `last(c)` be the last L row with byte c. C[b] is final, meaning no later row can
change it, after row `cf[b] = max_{c<b} last(c)`. A literal link (retained y with LF(y) retained) is *decidable by q n*
when `max(y, LF(y), cf[L[y]]) < q n`. That is, both endpoints have streamed and the bucket base of the destination is
final.

**Counts** (pooled over n = 105,298,817, m = 13,042,101, literal links 10,692,603):

| q (share of the stream) | F rows in final buckets | bucket bounds final | literal links decidable | same with C granted free |
|---|---|---|---|---|
| 0.25 | 0.00000 | 0.0116 | 0.00007 | 0.0446 |
| 0.50 | 0.00004 | 0.0278 | 0.00021 | 0.7387 |
| 0.75 | 0.00006 | 0.0365 | 0.00024 | 0.9224 |
| 0.90 | 0.00006 | 0.0365 | 0.00024 | 0.9814 |
| 0.99 | 0.00423 | 0.0618 | 0.02393 | 0.9994 |
| 0.999 | 0.00423 | 0.0618 | 0.02446 | 1.0000 |

The median over blocks of the median bucket-boundary finality row is 0.999998 n. The bytes most often last in L are '"'
(34), 'e', 'a', 't' and ':'.

**Consequence.** Any F-coordinate work inside the fused front is excluded: early links, bucket-front induction,
destination-ordered emission and F-piece emission. Before 90% of the stream only 0.024% of literal links are
decidable, against 98.1% if C were free. The C-known premise of R2/R3 held for the pre-#3940 Pass 1, which ran after
the whole L existed. It does not hold for the fused front.

Recovering C needs a count pre-pass. That means a second MTF decode at ≥ 20 slots a literal, or storing L (+n B of
traffic). See EL in s3.4.

**Corollary (argument, not a count).** Inside byte a's bucket, the destination of the i-th a-row is `C[a] + i`. The
front already emits exactly that bucket-relative order: byte a's queue holds the source ranks in destination order.
The rest of the destination needs C, and the retained status of F rows needs the L byte at each F row, which the
front sees only when it gets there. So the shipped per-byte queue is already the complete destination-side
intermediate the front can decide online. Everything that turns it into Links needs C.

Witness: `cd /home/user/mibz2/research/uc-intermediate/waves/W1/front-fused-construction && python3 cfinal.py all`
(output `cfinal_train.jsonl`).

### I2. Front-local arena sufficiency, and its equal-quality cost

**Operation.** Open's Narrow arena has 4 u32 a node: [side0 prev|next<<16, side1 prev|next<<16, width, word]. Its
two lists are:

- top = [image gaps in F order | domain nodes in L order];
- bottom = [domain gaps in L order | image items in F order], where the image gaps are in k-space.

This arena can be built **entirely inside the front's strip path** from front-local state:

- the previous domain node, the previous domain gap and the stream position x;
- per byte: has, first_item, first_tb, last_item, last_tb, first_igap and last_igap.

The only remaining piece is an **end stitch**. It adds the cross-byte image gaps in byte order, using
`base = Starts(thin)` (known at the end), closes both cyclic lists, and runs a `ret_start` post-pass over the strips.

The reason it works: within a byte, F order equals arrival order because LF is order-preserving inside a byte. The
k-space width of a within-byte image gap is the `thin_before` difference, which the front already writes into the
strip record. C enters only at the ≤ (bytes with strips + 1) cross-byte gaps.

**Exactness (E0).** The two arenas were compared as a labelled isomorphism of both cyclic lists: equal widths and
words, a consistent node correspondence, consistent prev fields, and list lengths n - 1. `widest` and `ret_start`
are equal too.

- Result: **117/117 TRAIN blocks exact**; 375,526 strips, 886,466 nodes (2.3606 a strip), 1,238,566 link patches
  (3.2982 a strip) and 72.03 bytes with strips a block.
- Mutation selftest (`FFC_SELFTEST=1`, 8 blocks): a width +1, a word bit flip and a label swap are each detected.
- Witness files: `arena_iso_train.txt`, `selftest_train8.txt`.

**Cost (E1, Callgrind with branch simulation, all 117 blocks).** Both sides are safe Rust from the same compiler, and
the shipped side is a line-for-line copy of `rank_nodes_from_edges`. Per strip:

| function | Ir | Bcm (mispredicts) |
|---|---|---|
| `arena_shipped` (separate pass) | 130.1 | 0.632 |
| fused strip path increment (`front_fused` - `front_shipped`) | 126.0 | 0.644 |
| end stitch | 2.28 | 0.0172 |
| `ret_start` post-pass | 15.30 | 0.0354 |
| **fused total** | **143.6 (+10.4%)** | **0.697 (+10.2%)** |

At equal quality, then, fusion **moves** the arena's instructions and mispredicts into the front; it does not remove
them. The strip read-back and the separate loop header are worth less than the per-byte state traffic the fused form
adds: three loads and three stores of last_item, last_tb and last_igap, plus the branch on `has` and on the gap
predicate.

Native-equivalent count: 143.6 - 2 × 3.30, since a native patch is one u16 store where safe Rust does a u32
read-modify-write. That gives **137 uops a strip = 34.2 cycles at the 4-wide floor**. The R2 check's open residual
needed ≤ 5.3, so it misses by 6.5x. The prior's implicit-link premise does not apply, because the shipped eliminator
splices explicit prev/next fields.

Witness:

```
cd /home/user/mibz2/research/uc-intermediate/waves/W1/front-fused-construction
S=/tmp/claude-0/s/999598212557/scratchpad/ffc; mkdir -p $S
python3 dumpruns.py $S/train.bin all && python3 dumpruns.py $S/train8.bin 8
(cd rs && CARGO_TARGET_DIR=$S/target cargo build --release)
FFC_SELFTEST=1 $S/target/release/ffc-arena $S/train8.bin both
$S/target/release/ffc-arena $S/train.bin both                # -> arena_iso_train.txt
valgrind --tool=callgrind --branch-sim=yes --callgrind-out-file=$S/cg.out $S/target/release/ffc-arena $S/train.bin both
callgrind_annotate --inclusive=yes --threshold=100 $S/cg.out | grep -E 'ffc_arena::(front_fused|front_shipped|arena_shipped|stitch|starts_post|copy_strips) \['
```

Inclusive counts on TRAIN (Ir / Bc / Bcm):

| function | Ir | Bc | Bcm |
|---|---|---|---|
| front_fused | 250,024,420 | 34,255,111 | 639,251 |
| front_shipped | 202,714,196 | 30,544,174 | 397,244 |
| arena_shipped | 48,847,938 | 6,388,405 | 237,420 |
| starts_post | 5,745,203 | 841,025 | 13,281 |
| copy_strips | 4,505,376 | 4,501,749 | 125 |
| stitch | 855,434 | 133,259 | 6,467 |

### I3. ThinQ compressibility vs the atlas wiring reopen condition

The per-byte u16 rank queues, pooled over 117 blocks (m = 13,042,101, 111,471 retained rows a block):

| format | B/row | KiB/blk | blocks > 128 KiB |
|---|---|---|---|
| u16 payload | 2.000 | | |
| shipped 2 KiB chunk span | 3.130 | 340.8 (ledger: 344 alloc / 211 payload) | |
| d8 (u8 delta from the byte's previous entry; escape > 255 as a 4 B record) | 1.0825 | | |
| windowed-delta W=16 (u32 base + u8 deltas a window of W entries) | 1.327 | 144.5 | 63/117 |
| windowed-delta W=32 | 1.205 | 131.1 | 30/117 |
| windowed-delta W=64 | 1.144 | 124.5 | 24/117 |
| windowed-delta W=128 | 1.113 | 121.2 | 24/117 |
| windowed-offset (random access within a window), W=16 | 1.72 | | 113/117 |
| windowed-offset, W=128 | 2.07 | | 116/117 |

d8 escapes are 268,984 = 2.06% of entries. Queue runs (maximal consecutive-rank runs in a byte's queue) are 0.5529 a
row, 7,211,278 in all. Escapes are 0.0373 a queue run and 0.0371 a thin run.

So the atlas size condition (≤ 1.1 B/row, < 128 KB a block) is met **sequentially** (d8, k-order) and nearly met with
W=128 windows. Random access with offsets cannot meet it (≥ 1.72 B/row).

Witness: `python3 thinq.py all` (output `thinq_train.jsonl`).

### I4 (supporting counts)

- **Early-push bound.** Suppose C were granted free (an oracle). A thin run of byte a at rows [s, s+w) whose image
  [f, f+w) has already streamed (f + w ≤ s) and is all retained could write its links run-level at emission. That
  covers 41.29% of thin runs, 38.93% of m and 47.48% of literal links, at 1.694 rows a run. Witness:
  `python3 early_links.py all` (output `early_links_train.jsonl`).
- **Band seeds.** There are 283,568 maximal bands (2,424 a block) and 273,566 k-space band starts with k > 0. Of
  these, **46.76%** (127,912) sit exactly at a (byte, thin_before) position where the front writes a strip of that
  byte. That information is already carried by the arena's strip nodes.

  The other 53.24% are source discontinuities or word changes of a target pair. Deciding them needs the source of a
  target, which is LF and therefore C (I1), or a word comparison. So the front can seed nothing new. Witness:
  `python3 seeds.py all` (output `seeds_train.jsonl`; the 24-block exploration in `seeds_train24.jsonl` gives
  0.4720).

---

## 3. FORECAST — FROZEN (written on TRAIN only; HELD never read; arithmetic in `price.py`, output `price.txt`)

All figures are x1 ms. Bar 9.80; destination gap 108.8-130.1. "lo" = pessimistic and "hi" = optimistic. Run
`python3 price.py` to reproduce every number below.

### 3.1 Body FWA — front-written Narrow arena (verdict: **sub-bar**, composition element)

1. **Signature.** MTF/RLE2 front (#3940) → the per-strip front path also writes Open's Narrow arena nodes and patches
   into `edges` → end stitch (cross-byte image gaps, list closure) → `ret_start` post-pass → shipped eliminate, seal,
   wire, chase and emit, all unchanged. It replaces the **arena** stage (`rank_nodes_from_edges` plus the strips copy
   into edges). Queues, strips and thin tables stay as shipped. New front state is the 7 per-byte fields of I2, about
   9 KiB.
2. **Constructor price (first).** These are per-strip costs moved into the issue-bound front at the frozen slot price
   (0.25 cycles a uop; lo at the front's 74.9% retiring, 0.334 cycles):

   | term | c | lo | hi |
   |---|---|---|---|
   | uops a strip | 137 | 137 | 64 |
   | issue cost | 5.28 | 7.04 | 2.47 |
   | mispredicts that move with the path | 1.92 | 1.92 | 0.28 |
   | arena residency at elimination | 1.00 | 2.50 | 0.30 |
   | **total constructor** | **8.20** | **11.46** | **3.04** |

   - **Uops.** 137 is the stitch and post-pass included, at equal quality (I2). The hi of 64 is a hand-scheduled,
     branchless strip path.
   - **Mispredicts.** 0.697 [0.697, 0.10] a strip, at 3.65 ns.
   - **Residency.** The front's OutQ16 stores (340.8 KiB a block) evict the 122 KiB arena from the 256 KiB L2 before
     elimination reads it. Elimination then makes its first touch of about 1,950 lines a block in L3, with the
     linked-list order only partly prefetchable.
   - **Guards.** The strip-count cap compare before each node write is included in the 137.
   - **Allocation.** The edges reservation is the shipped one: `edges` already holds 3 ns + 3 u32 for the arena.
3. **Consumer price.** Zero. The eliminator reads an identical arena (I2 isomorphism, same `widest` and `ret_start`).
   Spelling, tape, edited_length, CRC tiling and first touch are unchanged.
4. **Removed and net.** Removed: arena 9.80 [8.71 at 11.54 ns/strip, 9.80].
   - **Net vs shipped = 1.60 [-2.76, 6.76].**
   - Of this, **fusion-attributable = 1.60 [-2.76, 2.30]**. The hi above 2.30 is constructor tuning (a 64-uop
     branchless path) that a separate arena can take equally, which is "making the shipped constructor marginally
     cheaper". The fusion-only gain is the separate pass's hidden memory/dependency stall: 63.6 - 34.2 - 12.5 = 16.9
     cycles a strip = 2.60 ms, less 0.30 residency. That matches L246's ≤ 2.2.
   - Gap share 1.2-1.5%.
5. **Traffic.** No structure is removed: strips (38 KiB) are still needed by `ret_start` and seal, and queues stay
   as shipped. The working set change is ≈ 0. The arena lines are written earlier and may be refetched from L3 (the
   residency term). The DRAM B/B delta is 0 [0, +0.01]; no cliff credit applies.
6. **Exactness and malformed input.**
   - Exactness: by the I2 argument (arrival order = F order within a byte; k-space widths from `thin_before`; cross-byte
     gaps from Starts at the end), and checked 117/117 TRAIN plus mutation tests.
   - The front writes nodes before the post-front cap checks. Each node write is therefore guarded by the strip
     counter: node ids stay < 3·NARROW_STRIPS + 3 ≤ 65,535 and inside the reserved edges range. Past the cap the front
     stops writing nodes, sets a flag, and the block takes exactly the shipped refusal or fallback path. The fallback
     is charged at the shipped price, and it is the shipped path, so there is no new refusal point.
   - A primary row inside a strip is split exactly as `ranks.rs` 555-575 does. Primary validity and the single-cycle
     check stay where Open performs them.
   - Safe Rust indexing throughout, so no new unsafe. If native u16 patch stores are wanted, either split the side
     words into a u16 view in safe code or keep the u32 read-modify-write (+0.25 ms); neither needs B5.
7. **Atlas rows.** R2 streaming-induction residual: closed here (the per-strip measurement it asked for is 34.2
   against ≤ 5.3 cycles). L246: confirmed. None is escaped; this is a re-homing, not a new operation.
8. **Witness.** The I2 commands above, plus `python3 price.py`.

### 3.2 Body DQ8 — front-written u8-delta byte queues (verdict: **stop**)

1. **Signature.** Front thin path → per byte, a u8-delta queue (d8: first lane = r - last_a, then 1s; escape record
   when > 255), plus a u32 base every W = 128 entries for the destination-order variant. Two consumers:
   - **DQ8-K:** shipped k-order `wire_fwd_edges_aa` with a running prefix sum;
   - **DQ8-D:** the prior W1 destination-order DBands, rescued by the compact queue (I3), with window decode.

   It replaces the OutQ16 payload; DQ8-D also replaces the wiring backend excess.
2. **Constructor (front, per thin run).** Pack (queue cursor, last rank) in one u64 a byte, so the existing per-byte
   load/store serves both. The added uops are extract, sub, compare, insert d0, pack, plus a branchless escape record
   (2): **+7 uops = 5.13 ms**. The branchy alternative is +5 uops plus mispredicts on 3.71% of thin runs = 5.61. Range
   [7.82 at 8 uops with 74.9% retiring, 2.93 at 4 uops]. DQ8-D adds window bases at 0.73 [1.47, 0.50].
3. **Consumer.**
   - DQ8-K: prefix decode, +1 uop a row = 1.20 [1.81, 0.50], plus escape correction 0.90 [1.90, 0.45].
   - DQ8-D, inheriting W1's non-queue terms, which are 3.04 [4.37, 1.71]:

     | term | c | lo | hi |
     |---|---|---|---|
     | random window access (1.5-2 lines × 1.33 ns, × 827,858 bands) | 1.93 | 2.20 | 1.65 |
     | prefix decode from the window start plus escape probes | 2.50 | 4.06 | 1.00 |
     | in-band decode | 1.20 | 1.81 | 0.50 |

4. **Removed and net.**
   - DQ8-K removes 0.38 [0.15, 0.60]: the OutQ16 partial cliff credit plus half the chunk-end events. **Net -6.85
     [-11.38, -3.28].**
   - DQ8-D removes the wiring backend excess at the prior W1 figures, 3.81 [1.91, 7.63 ceiling], plus 0.30 credit.
     **Net -10.41 [-19.72, -0.16].**
5. **Traffic.** OutQ16 344 KiB alloc → about 190 KiB (d8 payload 117.8 KiB plus 2 KiB-chunk slack over about 72
   active bytes): -150 to -220 KiB a block. That gives 1.22-1.28 MiB + 0.88 = 2.10-2.16 MiB, still above 2 MiB, so
   partial credit 0.48-0.68 of OutQ16's 192 MB x4 cliff. That is ≈ 0.22-0.31 ms CPU (included) and **-0.22 to -0.31
   B/B** on the traffic cap. The cap relief is real but conditional on a CPU route below the cap, and is not counted
   toward the bar.
6. **Exactness and malformed input.** The decoding is lossless: escapes carry the full rank, and the prefix sum
   reconstructs u32 ranks exactly. The u16 epoch logic disappears. Malformed input follows the shipped queue caps.
7. **Atlas.** The wiring row's reopen condition (ThinQ ≤ 1.1 B/row) is **met** in size (I3), yet the body fails.
   Front emission (+5 uops a thin run = 5.1 ms) plus decode exceed the gather term the compaction removes. The random
   side of Links is untouched (I1 corollary).
8. **Witness.** `python3 thinq.py all; python3 price.py`.

### 3.3 Killed sketch CIE — elimination of block i-1 co-issued into the front of block i (verdict: **stop**)

The idea is that the front (74.9% retiring) and elimination (52.8% retiring) have complementary idle slots. Interleave
the BM8 right-end steps of the previous block's arena into the front loop.

- **Ceiling.** Idle slots of both stages are (11.1 + 3.0)% × 42 plus (18.9 + 3.2)% × 21.4 = **10.65** [9.66, 11.64].
  Wasted bad-speculation slots are not recoverable.
- **Realisation.**

  | term | c | lo | hi |
  |---|---|---|---|
  | fill of the ceiling | 0.5 | 0.25 | 1.0 |
  | register re-homing (16-20 uops a step, FJ1-check basis) | -2.45 | -2.70 | -2.20 |
  | step dispatch guard (1-2 uops a literal) | -1.15 | -1.54 | -0.77 |
  | second live scratch (previous arena plus tape, +0.5 MiB a worker) | -2.20 | -2.20 | -2.20 |
  | **net** | **-0.47** | **-4.02** | **6.47** |

- **Traffic.** +1.17 B/B.
- **Exactness.** Unchanged eliminator semantics; only the issue placement moves.
- **Atlas.** FJ1-class issue width. The hi is below the bar even at full fill. STOP.

### 3.4 Killed sketch EL — early literal links behind a count pre-pass (verdict: **stop**)

I1 forces C to come from a pre-pass. The gain is at most 38.93% of links taken out of the queue plus wiring: 8.29
[5.53, 12.62].

| cost | c | lo | hi |
|---|---|---|---|
| MTF re-decode for the counts (≥ 20 slots a literal) | 15.42 | 19.75 | 15.42 |
| per-thin-run push test (retained bitvector plus rank, 11 uops) | 8.06 | 9.52 | 6.59 |

**Net -15.19 [-23.74, -9.39].** STOP. Storing L instead of re-decoding costs +n B written and read (+0.5 B/B) plus a
count sweep, and is worse.

### 3.5 Band seeds (no body)

46.76% of band k-boundaries are strip positions already present in the arena. The rest need LF (I4), so the removed
cost is ≤ 0. No body.

**FROZEN.** The numbers in s3 are final for this wave. HELD (x1 ord ≥ 117; distinct ord % 50 == 25) was not read.

---

## 4. Decisions, counterevidence, next questions

**Decisions.**

- STOP the front-fused-construction family as a destination family. Its online-decidable output is bounded by I1 to
  L-order and bucket-relative facts: the queue, the strips and the arena. Producing the arena online costs what the
  separate pass costs (I2).
- FWA is recorded as a sub-bar composition element, fusion-attributable ≤ 2.3 ms x1.
- DQ8, CIE and EL are killed by their own numbers.

**Counterevidence and caveats.**

- **Code quality in E1.** Both sides are safe Rust in E1. The native shipped arena IPC (130 Ir in 63.6 cycles ≈ 2.05)
  is inferred from the stale 9.8 ms stage. If the shipped arena were faster after V6b, FWA's removable share shrinks.
- **Slot price.** The front's slot price assumes the 4-wide floor of the pre-#3940 TMA. The fused #3940 front has no
  measured TMA, so its real idle slots are unknown. CIE and every fused-slot price depend on this; lo is priced at the
  74.9% retiring.
- **Escapes.** The d8 escape rate (2.06%) and window sizes are TRAIN Wikidata-x1 figures. The distinct regime
  (m/n 0.2247) has more retained rows a block and was not priced; its larger queues would raise the DQ8 credit and the
  front cost together.
- **Early-push bound.** EL's 38.93% assumes an oracle C. It is an upper bound on gain, not a design.

**Next questions.**

1. **Implicit initial links (the R2 premise).** Is there an eliminator that consumes implicit array-order initial
   links, so that only spliced nodes need explicit prev/next and no materialisation pass is required? That is the only
   way past "the stores are the cost" for any arena producer. It is an elimination-family question (atlas
   right-end-elimination row), not a front one.
2. **Measured TMA for the #3940 front.** A slot-accounting check (Cachegrind Ir plus a VM reject-only timing) of the
   fused #3940 front would show whether it still has the 11% backend and 3% frontend idle slots of v0.5.33. Every
   fused-slot body, CIE included, depends on that.
3. **Sharper reopen condition for the wiring row.** Is there a ThinQ form the front emits at ≤ 1 slot a thin run
   (≤ 0.73 ms) and wiring decodes at ≤ 1 ns a band? For example, u8 low-rank bytes with a global 256-row epoch table
   in place of per-byte deltas. Without that, the atlas row's reopen condition should add "front emission ≤ ~1.3 ms x1
   and decode ≤ ~1 ns a band" to "≤ 1.1 B/row".
4. **For checkers.** Reproduce I1 (C-finality), I2 (isomorphism and the E1 per-strip counts) and I3 on TRAIN, then on
   HELD and the distinct DEV split.

## 5. Files

All under `/home/user/mibz2/research/uc-intermediate/waves/W1/front-fused-construction/`.

Scripts:

| file | what it does |
|---|---|
| `cfinal.py` | I1 census |
| `thinq.py` | I3 queue formats |
| `early_links.py` | I4 early-push bound |
| `seeds.py` | I4 band seeds |
| `dumpruns.py` | run dump for the harness |
| `price.py` | the frozen forecast arithmetic |

Outputs: `cfinal_train.jsonl`, `thinq_train.jsonl`, `early_links_train.jsonl`, `seeds_train.jsonl`,
`seeds_train24.jsonl`, `arena_iso_train.txt`, `selftest_train8.txt` and `price.txt`.

The `rs/` crate (`ffc-arena`) is an isolated, `#![forbid(unsafe_code)]` harness with its own workspace and target
dir. It contains:

- `front_shipped` and `front_fused`, emulating the `queue!`/`strip!` paths and the primary split;
- `fused_strip`, the front-local node builder;
- `stitch` and `starts_post`;
- `arena_shipped`, a line-for-line copy of `rank_nodes_from_edges`;
- `walk` and `iso`, the two-sided labelled isomorphism check;
- the mutation selftest.
