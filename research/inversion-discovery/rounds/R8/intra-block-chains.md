# R8 intra-block-chains: frame R copy route with 8-16 independent gap-arithmetic chains per block

State: FINAL (2026-12-24), round R8, inventor, build-free. Verdict: **STOP (scoped, 10 GB/s)**. The select
structure exists inside the byte limit, chain anchors are free and the source restriction is mild, but the central
ledger is 95.3 ms against A_10 = 72.0 ms before any parse acquisition, and the realised select fails the 2.5 ns kill
line at the central price (2.96 ns). The most favourable corner leaves 10.0 ms (1.69 ns per phrase, 0.66 ns per run)
for an acquisition that has no constructor. Scripts, raw outputs and the Lean file are in `rounds/R8/intra-block-chains/`.

## Question
W6-1 / R5 RANKING N1, with the changed premise of the P11.1 addendum: the gather-free K-T16 lane-step (one 16-B record
load per lane, 3-compare window, 16 independent lockstep lanes) is measured at 2.07-2.16 ns VM, adopted as the realised
i9 price by the P9.3 convention. The task premise was B2 + table = 15.14M x (2.07..2.16 + 0.169 x 3.12) + 13.02 =
52.3-53.7 ms at 4 B/run. Decide:
1. a <= 5 B/run select structure whose select really is one 16-B line load plus a <= 3-4 compare window;
2. its window-step and L2 census on the B2 first-visit stream;
3. chain anchors, and the phrase penalty when sources must be already decoded;
4. the parse acquisition, or the budget left for it;
5. copy bytes, RLE1, CRC, stitching and malformed input.

Kill lines from the ranker: realised select > 2.5 ns; table > 5 B/run at median r_b; source restriction > +15% phrases.

## Mechanism or bound (exact)

Conventions (R1): F = sorted(L); psi is an interval exchange whose r pieces are the F-images of the maximal L-runs, in
byte-major F-order. For an F-row y in piece k, psi(y) = Lstart[k] + (y - Fstart[k]). A one-sided gap-arithmetic copy
t <- s carries x_{t+d} = x_{s+d} + g while both pre-rows lie in one piece. At a crossing it needs psi(y) for the exact
target pre-row y = y_s + g, i.e. y's piece. That is the select.

**M1. The F4 line table (from maximal runs only).**
- Pieces are cut into sub-pieces of width <= 511 (an IET piece may be cut anywhere, so this is exact). That adds
  0.7-1.9% pieces.
- They are packed greedily in F-order into 16-B lines of <= 4 slots. A line holds one byte bucket, is <= 511 rows wide,
  and spans an L-range of <= 65,535 from its first slot. Layout, 4 x 32-bit words:
  - dw0 = Fbase:20 | o1:9 | f0 f1 f2;
  - dw1 = Lbase:20 | o2:9 | f3 | oE[7:9];
  - dw2 = l1:16 | l2:16;
  - dw3 = l3:16 | o3:9 | oE[0:7].
  Here o_k = Fstart(slot k) - Fbase (an unused slot gets o_k = oE), oE is the line width, l_k = Lstart(slot k) - Lbase,
  and f_k is a per-slot anchor flag.
- Select inside the line: yr = y - Fbase; one end compare (yr < oE); three interior compares (yr >= o1, o2, o3); blends
  for (o, l); psi(y) = Lbase + l + yr - o.
- Bytes (`layout.jsonl`, 11 blocks, applied to the manifest r_b of all 233 blocks):

  | r_b | B/run | table |
  |---|---:|---:|
  | median 56,032 | **4.38** | 239.5 KiB |
  | p90 99,380 | 4.20 | 407.6 KiB |
  | max 179,972 | 4.13 | 725.9 KiB |
  | pooled | 4.24 | |

  - Tables of <= 256 KiB: 152/233 blocks, holding 54.0% of runs. Tables of <= 192 KiB: none.
  - Variants: F4b (10/15-bit fields) is 4.13 B/run pooled. F5 (5 slots, 8/11-bit) is 3.97 pooled, but 4.40 at the
    median and its 5 compares exceed the window bound. F3 (absolute fields) is 5.34. Absolute 8 B/run is 438-1,406 KiB.
- **Predicted line by gap arithmetic.** The strand state carries (row, line, slot, Fbase, Fend) of the source pre-row.
  - If y lies in [Fbase, Fend) of the source line la: 1 load.
  - Otherwise: predict la +- ceil(distance beyond the line / its width); load; step +-1 (galloping beyond 3).
  - A tier-2 variant (an L1 row directory of 2 B per 512 rows, 3.4 KiB) gives no gain (1.20 against 1.21 loads) and is
    not used.
- **Balancing.** None beyond the 511-row cut. A balanced move structure bounds the window only mid-copy. At first
  visits the distance is set by the sparsity of decoded rows: 5.9-6.1% of first visits have >= 9 unvisited pieces
  between target and source. Splitting cannot remove that.
- **Build from runs:**
  - byte-major placement (Pass-1-like scatter);
  - F-starts by prefix sum;
  - field packing;
  - anchor flags.
  Priced below.

**M2. Chains and anchors.** These are known *rows*, not known text offsets.
- Anchors are p plus up to K-1 = 1,023 width-1 runs at row quantiles (395-700 distinct per block).
- Every visit of a width-1 run is its first visit, so B2 forces a select there. The select's line carries the slot flag,
  so a chain detects arrival at the next anchor for free.
- The last chain's arrival at p is detected the same way once {LF(p)} is a singleton sub-piece. On all checked blocks it
  already is (0 extra cuts).
- C = 16 lanes take the K segments in anchor-row order (list schedule). Text offsets are learned only at the stitch
  (R7 D0: follower and length per segment, then a prefix sum). Sources are segment-relative and are re-based there.
- No ISA sample, walk or certificate is needed to place anchors. That is the positive sub-result: the "anchors at known
  text offsets" premise of N1 is unnecessary.

**M3. Source-restricted parse (exact model).**
- tau[t] is the decode time.
  - M1 is the idealised equal-segment lockstep: tau = loc*C + seg. It needs known offsets.
  - M2 is the realisable anchor-row list schedule: tau = (start + loc)*K + seg.
- A source s is allowed iff tau[s] < tau[t]. Byte pacing preserves the lag along the copy. Phrases are cut at segment
  ends; M2 also caps sources at their own segment end, which is conservative.
- The longest allowed factor is max(lcp) to the nearest smaller-tau rank on each side (sorted-list range-min, as
  census-text). Greedy is optimal per segment because the allowed set is suffix-closed.
- Variant (ii) adds s < t, i.e. a sequential text-order consumer (the OPL K loop). It needs one PSV pass per segment.

**M4. B2 in any decode order (Lean, `lean/TauFirstVisit.lean`).**
- Statement: if every non-anchor position is either a select or a non-crossing copy step from an earlier-decoded
  position in the same L-run, then every tau-first visit outside the anchors is a select. Counting form: countP(first
  and not anchor) <= countP(select) over any position list. Axioms: propext only.
- With anchors' arrivals also selects (M2), the multi-chain decoder pays **>= r - 1 selects per block** = 15,141,369 x1.
  Chains do not lower B2.

## Exactness
- **Laws.**
  - psi(y) = Lstart + y - Fstart is asserted on every row of 11 blocks.
  - F4 encode/decode round trip (`f4check.py`): psi decoded through the 16-B lines (window + blends) equals psi on all
    n rows of blocks 34, 380 and 270. Anchor flags round-trip (565/649/395), and every anchor pre-image is a
    singleton sub-piece.
  - Census asserts (every event, every config, 11 blocks):
    - the target piece is the F-image of x_q's run;
    - the source pre-row is never in the target's piece (B2);
    - the sequential tau model reproduces census-text z exactly;
    - in variant (ii) every source satisfies s < t.
  - Lean M4 checks clean (exit 0; `lean_axioms.out`).
- **Multi-cycle / crafted L (R7 contract).**
  - Chains generate psi-orbit facts from pieces by counting.
  - Gap steps are bundle rigidity inside one piece, which is orbit-local *if* the crossing detection is exact (see
    Charged budget item U).
  - The stitch accepts only under three conditions, otherwise it routes to the walk (Open), as R7 D0 and
    cycle-certificate C (`chain_delivers`, `chain_closure`) require:
    - the followers form one K-cycle from the root segment at p;
    - every segment length is >= 1 and they sum to n;
    - each chain stays within n bytes.
  - Chains on cycles that avoid p never reach the root's follower set and are rejected.
  - A crafted L whose non-root cycles carry anchors cannot pass, because the root chain closes after c < n bytes.
- **Periodic blocks (R1 Q1).** The root chain closes at p after |u| bytes. Emit u^inf cut at n (`walk_repeat`) or route
  to Q1 reduction. Both are exact. None of the sampled blocks is periodic.
- **Primary row.** The root anchor is p at time 0, and the end of the text is the arrival at p, which is flagged.
- **RLE1 and CRC.** The consumer writes pre-RLE1 T in decode order. The fused settle (RLE1 + CRC-32 over post-RLE1
  bytes) then runs once over the finished T in text order. Stitch seams are therefore never RLE1 seams, and
  RunUnfinished, CRC mismatch and bad origPtr exit as today. The settle must be a separate text-order pass: charged.
- **Not exact as stated:** nothing in the mechanism. The open items are the unpriced components listed under item U,
  not exactness failures.

## Counts
- **Blocks.** 11 blocks, all fresh except 270 (the unique max-r block, used by the R4 check) and none of R5 N1's set.
  - Fit: 34 (median r), 101 (p75), 158, 173 (p90), 51 (p95).
  - Held-out: 223, 317 (median), 381, 384, 380 (p90), 270 (max).
- **Commands.** See Replay. Raw outputs: `layout.jsonl`, `chains_{a,b,c,d}.jsonl`, `agg.out`, `f4check.out`,
  `price.out`.

| block | split | r | F4 KiB | z (LZ77) | (i) M1C16 | (ii) M1C8 | (ii) M1C16 | (i) M2C16K1024 (K_eff) | loads better / blind / worse side | miss 256K / 192K | lane eff |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|---|---:|
| 223 | held | 55,837 | 239 | 22,125 | 1.0042 | 1.211 | 1.334 | 1.0196 (510) | 1.200 / 1.464 / 1.728 | 0.069 / 0.188 | 0.902 |
| 34 | fit | 56,032 | 240 | 22,457 | 1.0076 | 1.164 | 1.257 | 1.0227 (565) | 1.204 / 1.475 / 1.745 | 0.069 / 0.179 | 0.945 |
| 317 | held | 56,161 | 241 | 22,251 | 1.0041 | 1.325 | 1.302 | 1.0175 (512) | 1.194 / 1.445 / 1.697 | 0.069 / 0.199 | 0.930 |
| 101 | fit | 65,253 | 275 | 24,396 | 1.0042 | 1.235 | 1.345 | 1.0165 (426) | 1.166 / 1.394 / 1.623 | 0.093 / 0.270 | 0.907 |
| 381 | held | 74,024 | 311 | 28,350 | 1.0019 | - | - | 1.0156 (600) | 1.167 / 1.375 / 1.584 | 0.192 / 0.374 | 0.921 |
| 158 | fit | 79,375 | 331 | 30,001 | 1.0055 | - | - | 1.0180 (525) | 1.165 / 1.386 / 1.607 | 0.234 / 0.419 | 0.902 |
| 384 | held | 87,111 | 356 | 33,608 | 1.0046 | - | - | 1.0171 (700) | 1.199 / 1.462 / 1.726 | 0.279 / 0.454 | 0.896 |
| 173 | fit | 98,989 | 406 | 36,410 | 1.0011 | 1.135 | 1.171 | 1.0129 (548) | 1.152 / 1.359 / 1.565 | 0.367 / 0.525 | 0.895 |
| 380 | held | 99,672 | 409 | 37,461 | 0.9995 | 1.148 | 1.196 | 1.0143 (649) | 1.184 / 1.416 / 1.648 | 0.373 / 0.527 | 0.944 |
| 51 | fit | 112,876 | 458 | 41,968 | 1.0025 | 1.138 | 1.168 | 1.0128 (633) | 1.167 / 1.389 / 1.612 | 0.406 / 0.543 | 0.951 |
| 270 | held | 179,972 | 726 | 59,392 | 1.0000 | 1.098 | 1.118 | 1.0043 (395) | 1.064 / 1.154 / 1.243 | 0.668 / 0.756 | 0.873 |

**Pooled (event-weighted, M2C16K1024).**
- Window loads per select:
  - better side: **1.156**;
  - side-blind (mean of the two sides' nearest decoded rows): **1.363**;
  - worse side: 1.570;
  - scan-only predictor: 1.33 (better side) and 1.99 (worse side).
- The predicted line is exact on 93.5% of selects (6.5% need > 1 line; 0.9% are off by >= 9 lines). On the better
  side, 1.5% of targets lie >= 9 lines from the nearest decoded row's line (sparse decoded regions).
- Piece distance to the nearest decoded row: 1 on 58%, >= 9 on 6.1%.
- Lane event efficiency 0.911 (K=1024 anchors; K=128 gives 0.68; static M1C16 0.72).

**Source restriction (pooled):**

| model | phrases vs z |
|---|---:|
| (i) M1C8 / M1C16 | +0.2% / +0.3% |
| (i) M2C8K512 / M2C16K1024 | +0.9% / +1.4% |
| (ii) text-order consumer, M1C8 / M1C16 (8 blocks) | **+16.3% / +21.0%** |
| own segment only (R7 M5, K=16) | +88.7% |

- Under (i), 92% of copies take cross-chain sources and 46% take text-later sources.

**L2 (64-B, 4-way LRU, table traffic only; one block owns the core).**
- Median blocks: miss 0.069, the compulsory floor of 4.38 B/run / 64.
- Run-weighted over 233 blocks (miss vs table-KiB curve from 11 blocks): **0.1685 at 256 KiB**, 0.307 at 192 KiB,
  0.529 at 128 KiB. That reproduces N1's 0.169; the R5 N1 reference stream on the same blocks gives 0.297 pooled.
- Fallback for blocks whose table cannot own L2 (46% of runs): pay the simulated misses (priced). Routing them to Open
  would cost about 0.46 x 188.90 = 87 ms (Open's Runs->Output, map/prices.md s0), more than A_10 by itself.

## Charged budget
x1 ms pf. A_10 = 72.01 = cap 119.16 - consumer K 47.15 (R1 OPL check). K already holds copy bytes (19.43), settle
RLE1+CRC at the measured settle_l1_byte, and the OPL corrections. `price.py` -> `price.out`.

Select price = (loads x lane-step + decode allowance + miss x 3.12) / lane efficiency:
- lane-step 2.07-2.16 (P11.1 addendum, VM, realised by convention);
- decode allowance (CA) 0.05-0.10 (1-2 uops/lane-step x A-uop 0.0513, R4);
- miss surcharge 3.12 = rand_hop_mlp_open_l3 4.45 - _l2 1.33 (i9p:4968, i9p:4961).

| item | floor | central | pess | basis / labels |
|---|---:|---:|---:|---|
| B2 selects, r - 1 = 15.14M | 44.95 | 57.87 | 73.91 | floor: better side 1.156 loads, LS 2.07, miss 0.1685, eff 1 (CA: block pipelining). Central: side-blind 1.363, LS 2.115, eff 0.911. Pess: worse side 1.570, LS 2.16, miss 0.307 (192 KiB left for the table) |
| parse crossings beyond B2 | 0 | 5.61 | 26.75 | 0 (B2 bound only) / best known parse dpc0 +0.097 r / LZ77 +0.362 r (R5 parse-vs-ranks), same price. Central does NOT charge dpc0's 1.26 z copies (optimistic by up to 0.26 x 19.43 = 5.0 ms) |
| table build from runs | 13.02 | 17.50 | 26.34 | r x pass1_thin_run 0.86 (i9p:5167, R5 CA); + psum_avx2 0.296/run (s5); pess Pass-1 bottom-up 21.86 (R3) + psum |
| anchors (flags; 395-700/block) | 0 | 0.78 | 2.65 | fused / 1 uop per run (0.0513) / cmp8_ssse3 0.175 per run (s5) |
| D0 stitch, segment-relative sources | 2.75 | 8.45 | 14.14 | R7 segment-stitch-delivery: E 1.81-5.41, C 3.65-20 ns x 238.6K starts, P, RB 0-3.89 |
| source restriction (i), consumer side | 0.07 | 0.81 | 1.62 | copy-class delta +0.37%; + source written-distance class +3.79%; x K copies 19.43 (OPL); pess 2x (CA) |
| tau-order consumer, settle as separate text-order pass | 1.26 | 3.77 | 6.35 | n x re-read 0.006 (i9p:4874) .. 0.0303 (i9p:4881) ns/B (CA: L3 sequential read not on the sheet) |
| closure / malformed-input checks | 0 | 0.51 | 1.02 | R7 cycle-certificate closure: fused .. z x cmp8 0.175; Q1 ~0.001 |
| **subtotal before acquisition** | **62.05** | **95.30** | **152.79** | vs A_10 72.01 |
| **residual for acquisition + per-phrase handling** | **+9.96** | **-23.29** | **-80.78** | floor: 1.69 ns/phrase (z' = 1.0142 z = 5.907M), 0.658 ns/run |

**Realised select excluding misses, against the 2.5 ns kill line:** floor 2.44 (passes by 0.06), **central 2.96
(fails)**, pess 3.49.
- The task premise (1.0 load per select, no decode allowance) is optimistic by about 4.6-5.1 ms. B2 + table at the
  census floor is 57.97 ms (premise: 52.3-53.7) and 75.37 at central.

**Item U: unresolved components inside the residual (no constructor anywhere in R1-R7).**
- source discovery: the nearest decoded row per phrase. All-row inserts are >= 140.5 ms (R5); a held-only index
  reaches less;
- length determination;
- sparse crossing detection: knowing, without stepping, when the source and target pre-rows leave their common piece;
- source-strand state availability: the (row, line, slot, bounds) of an implicit source row;
- per-phrase control.

Sketch, argued and not proved:
- two accesses per phrase (source query + source state) cost 7.9 ms at L1 MLP 0.67 (CA, contradicted: the table
  already fills L2) and 15.7 ms at L2 MLP 1.33;
- one mispredict per phrase is 21.6 ms (i9p:5146);
- with the best known parse's crossings (+4.36 ms at the floor price) the floor residual is 5.6 ms = 0.95 ns/phrase =
  0.37 ns/run.

**Realisation evidence applied.**
- Every select is priced at the measured gather-free lane-step times its census window steps, never at one MLP hop.
- Misses come from the residency simulation, not from the MLP mix.
- Record emission and segment control use R7's realised ranges, including the P10.2 20 ns/start high end.
- VM timings are used only as the P11.1 convention price; nothing is VM-accepted.

## Verdict
**STOP (scoped).** Scope: Runs->Output at 10 GB/s (A_10 72.0 ms pf x1), one-sided gap-arithmetic copy decoders with
>= 8-16 independent chains inside one block, single-line select structures (<= 5 B/run, one 16-B load, <= 3-4
compares), at the P11.1 measured gather-free price.

Kill lines:
1. **Realised select > 2.5 ns: HIT at central (2.96).** It passes only at the better-side floor (2.44). No parse is
   known to choose sides by line distance; R5's select-minimising parses pay +12-35% copies.
2. Table > 5 B/run at median r_b: **passes** (4.38). But only 54% of runs sit in blocks whose table owns a 256 KiB L2.
3. Source restriction > +15%: **passes** for decode-order sources (+1.4%). It **fails** for a text-order consumer
   (+16-21%), so the design must use a decode-order consumer plus a separate text-order settle (charged).

Ledger: central 95.3 ms > 72.0 before any acquisition. Floor 62.05 leaves 9.96 ms (1.69 ns per phrase, 0.46 mispredicts)
for the entire parse acquisition, which is unresolved (item U). This repeats no earlier STOP. The changed premises are
the measured 2.07-2.16 select (P11.1), chains instead of one chain per block (R5 Claim D), and anchors at known rows
instead of known offsets.

Positive sub-results for the principal:
- (a) **F4 lines**: an exact 4.13-4.39 B/run single-line psi select table built from runs (psi decoded on all rows of 3
  blocks).
- (b) **Free chain anchors**: flagged width-1 runs, detected by the select that B2 forces anyway. No ISA sample or text
  offset is needed; D0 stitching supplies offsets.
- (c) **B2 holds in every decode order** (Lean), so chains never reduce the r - 1 selects.
- (d) **The source-restriction penalty is a consumer-order question**: +1.4% (decode order) against +16-21% (text
  order).

Reopen only with all three of:
- a select window <= 1.15 loads for *parse-chosen* sources at the central lane-step, or a lane-step <= 1.78 ns at
  1.363 loads (the 2.5 ns kill line);
- residency with <= 0.07 run-weighted misses, i.e. tables of <= 3 B/run at p90;
- a constructor for item U priced below the residual.

## Replay
From `/home/user/mibz2/research/inversion-discovery/rounds/R8/intra-block-chains/` (each call < 1 min, <= 3 blocks):
```
python3 -B layout.py 34 223 317 101 173 380 51 270 > layout.jsonl && python3 -B layout.py 158 381 384 >> layout.jsonl
python3 -B chains.py --ii 34 223 317 > chains_a.jsonl
python3 -B chains.py --ii 101 173 380 > chains_b.jsonl
python3 -B chains.py --ii 51 270 > chains_c.jsonl
python3 -B chains.py 158 381 384 > chains_d.jsonl
python3 -B agg.py > agg.out && python3 -B price.py > price.out
python3 -B f4check.py 34 380 270 > f4check.out
~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean lean/TauFirstVisit.lean   # silent = checked (axioms: propext)
```
Oracles sa, lcp and isa are used for counting only (visit order, LZ factors, census). The table, anchors and the psi
decode use maximal runs and p only.
