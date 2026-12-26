# Frozen build-free cost model, UC intermediate campaign (W0, frozen before W1)

Frozen 2026-12-26 before any W1 forecast. Later corrections are appended in "Corrections (append-only)"; nothing
above that heading is edited after the freeze. Every forecast in this campaign is priced with this file and its
inputs (`inputs/`, exact copies, `inputs/PROVENANCE.md`).

## 0. Units, anchors and the bar

- **x1 ms**: charged decoder CPU over the 233 Open blocks of `corpora/wikidata.bz2` (SHA-256 `82f65ace...915`), at
  i9-10900K ten-worker `decode_parallel` (10t_direct) prices. Wikidata x4 is four of these.
- **wall**: public Rust `decode_parallel`, 838,800,784 fresh contiguous bytes, ten unrestricted workers, i9-10900K.
  Released 0.5.38: **125.77 ms**. Destination: **83.88 ms** (10 GB/s). No cloud wall time is evidence here.
- **Conversion x1 -> wall** (inputs/pic-DECISION.md s2, verify-accounting): **0.385 ms wall per model ms x1** for a
  single-stage change; **0.322** for a composed change (kappa composition 1 - 0.1641). Range for a forecast:
  [0.322, 0.413].
- **Destination arithmetic.** 125.77 - 83.88 = 41.89 ms wall = **108.8 ms x1** at 0.385 (single) to **130.1 ms x1**
  at 0.322 (composed). Independently, the traffic cap E2 (s4) must be lifted.
- **Materiality bar (frozen): 9.80 ms x1 net** = 3% of 125.77 ms (3.77 ms wall) / 0.385. A forecast is admissible to
  checking only if its inventor's central net is >= 9.80; a check must reproduce >= 9.80 at its own central
  (checked bookkeeping read with the 1.3x margin, s3). Below the bar a body is recorded as a composition element.
- **Destination relevance (frozen).** Each ranked body also reports the share of the 108.8-130.1 ms x1 gap it closes
  and its traffic delta in B/B. A body that cannot close >= 25% of the gap even at its free ceiling is not a
  destination body (it can still clear the bar).

## 1. Stage table for 0.5.38 on 10t_direct (x1 ms)

The direct route has no measured 0.5.38 stage split. The table starts from the measured 0.5.35 call (329.4 ms x1 at
135.9 ms wall, bundle 6239a09c) and its corrected stage map (inputs/pic-DECISION.md s2, inputs/pic-vocab_prices.md
corrections), then applies the measured 0.5.36-0.5.38 changes that reach this call. Lane = what an intermediate
representation can replace.

| stage | 0.5.35 corrected | 0.5.38 estimate | basis | lane |
|---|---:|---:|---|---|
| magic scan | 3.6 | 3.6 | DRAM-bound, unchanged | no |
| scan + Huffman | 37.9-39.2 | 37.9-39.2 | unchanged kernels | no |
| MTF/RLE2 + Pass 1 (thin/thick split, OutQ16 pushes, strips) | 32.5 + 34.5 = 67.0 | **~40-44** | #3940 front ranks writes Pass 1 from the MTF front; realised 1.16-1.29x its checked 21.0 => 24.4-27.1 removed. Residual queue pushes inside the front: **~8-12** (not separately measured) | queue part only |
| arena (elim_construct) | 9.8 | 9.8 | 11.54 ns/strip x 755,021 (STALE before V6b) | **yes** |
| eliminate (Rauzy right-end steps, BM8) | 18.2-24.6 | 18.2-24.6 | 6.8-9.2 ns/step x 2,668,970 | **yes** |
| seal (bands, dictionary, inline16, long tape) | 10.8 | 10.8 | 13.0 ns/band x 827,858 | **yes** |
| wiring (`wire_fwd_edges_aa`, scalar on direct) | 20.42 | 20.42 | measured scalar; +7.63 of it is backend stall on the cold Links tail | **yes** |
| `interval_rle::edited_length` + page-tape `record` memset | (in other) | ~3-5 | tape memset 153.6 MB x4 = 38.4 MB x1; plus cliff misses (s4) | **yes** |
| chase (12-lane tour of Links) | ~29.2 | 29.2 | 0.98 ns/hop par_fused x 1.12 direct factor (derived, not measured) | **yes** |
| spelling in-loop work | 31.5 | 31.5 | 24.86 M short codes at 2.98 cycles + 1.708 M LONG visits at 46.8 cycles | **partly** (per-event part) |
| first touch (fresh output, in situ) | 70.2 | 70.2 | 218,452 faults x 5,308 cycles = 59.2 kernel + 11.0 user | no (owner lever) |
| CRC + RLE1 + stores | 12.75 + 3.63 + 3.56 | same | byte-proportional | no |
| fallback, other | ~7 | ~7 | | no |
| **total** | **329.4 measured** | **~300-306** | 0.5.38 wall 125.77 = 0.925 x 135.9; at 0.385 that is ~26 ms x1 off, matching the #3940 removal | |

**The lane pool** (what this campaign may replace): queue pushes ~8-12 + arena 9.8 + eliminate 18.2-24.6 + seal 10.8
+ wiring 20.4 + edited_length/tape ~3-5 + chase 29.2 + spelling per-event work ~31.5 = **~131-144 ms x1**, at 26.57 M
visits that is **4.9-5.4 ns a visit** all in, of which construction is ~2.6-3.0 ns a visit and consumption ~2.3.
Even deleting the whole pool reaches only 300 - 137 = ~163 ms x1, i.e. 125.77 - 0.385 x 137 = **73 ms wall before
E2**; at composed conversion 81.7 ms. So the destination needs nearly the whole lane pool removed, **or** lane cuts
composed with front-end and output-lane cuts. The lane's honest destination share: a body removing X ms x1 closes
X / 108.8 to X / 130.1 of the gap.

## 2. Unit prices (i9, ten workers) to use bottom-up

Primary table: `inputs/pic-vocab_prices.md` (47 atlas primitives plus the append-only corrections). The ones every
intermediate body will need:

| primitive | ns (10T) | note |
|---|---:|---|
| removed visit, realistic | 2.17 (2.6 optimistic) | chase 1.10 + spelling share; NOT 4.02 |
| chase hop, 12 lanes, Links ~442 KiB | 1.10 | MLP-bound gather; a hop into an L1-resident table is not cheaper per hop by more than the dependent-load chain allows |
| dependent load, L1 (<= 32 KiB) | 1.02 | 1 lane; with k independent lanes divide by min(k, ~10) |
| random gather, L2 with MLP | 1.33 | |
| random gather, L3 | 4.45 | |
| DRAM dependent hop | 87.8 | |
| branch mispredict | 3.65 | count every data-dependent exit (band crossings, run ends, length classes) |
| thin run in a vector pass (Slot8-style) | 0.86 | 0.5.33 Pass-1 thin-run price |
| thick strip boundary | 12.1 | Pass 1; arena 11.54 |
| elimination step (BM8, all in) | 6.8-9.2 | |
| seal per band / long band | 13.0 / +18.5 | |
| wire per band (backend-stalled) | 8.65-9.22 | 3.5-4.0 ns marginal for a removable literal band (8.1 distinct) |
| select on runs (psi select table, single line) | 2.96 realised | 2.5 was the R8 kill |
| short-code spell | 2.98 cycles (0.61 ns) | |
| LONG visit spell | 46.8 cycles (9.6 ns) | |
| LZ77 record consumer (realised, VM -> i9) | 42-47 cycles (8.6-9.7 ns) a record | R7 W8-2 / P11.2, standard wild-copy consumers |
| hash intern a word | 65-75 | |
| radix pass, 8 B records, L2/L3 | 2.85-4.1 a record | |
| sequential DRAM write at ten workers | 0.62 ns/B | spelling at ten threads sits at this |

## 3. Charging rules (from measured wins and losses)

1. **Charge every indirect access, allocation, guard, construction step, ordering transformation and downstream
   cost.** A new table read per hop is priced at its residency (L1/L2/L3), never as free, and capture-time tables are
   charged per block (CSP lesson: priced 0.72 ms x1, measured +1.9-2.0 VM ms a pass; inputs/pic-vocab_lessons-R1.md).
2. **Bookkeeping margin 1.3x** on checked bookkeeping of copy/skip bodies (C1 #4010: twin-copy bookkeeping measured
   71.7 vs 29.44 single-priced, 55.6 checked).
3. **Realisation.** Single bodies realised 1.16-1.29x their checked saving once (#3940, front ranks, read on
   `api_s`), but stacks of 4-9 planner-priced bodies composed at median 0.712 and the robust pairwise c is ~0.88.
   Use 0.88 when two or more bodies compose.
4. **Byte-proportional time is not removable by visit-structure changes**: spelling at ten threads sits at the DRAM
   write price (209.7 MB x 0.6196 ns/B = 129.9 ms x1 vs spell+check 127.8); visit cuts save 2.17 ns a visit, not
   the whole spelling share.
5. **Constructor first.** Price the constructor completely (every pass over runs, every sort, every table, every
   guard) before any consumer saving. Almost every prior representation died there (s6).
6. **Malformed input.** A body must refuse or fall back exactly where Open does (non-single-cycle, invalid primary,
   over-cap blocks) without reading uninitialised or out-of-bounds memory. Fallback cost on refused blocks is
   charged at the shipped fallback price. Distinct blocks (held-out regime) must be priced separately: m/n 0.2247 vs
   0.1267, 4.45 vs 7.89 B a visit, median 207K vs 102K visits.
7. **Held-out discipline.** Forecasts are frozen on the train split (x1 ord < 117; distinct ord % 50 == 0) before
   any held-out split is read (x1 ord >= 117; distinct ord % 50 == 25).

## 4. Traffic term (E2) and the working-set cliff

- 0.5.35 measured DRAM traffic 4.121 B/B (reads 1.80, writes 2.31) at 25.45 GB/s = 75% of 33.9 GB/s; floor 1.407
  B/B; **induced 2.709 B/B (65.7%)** = per-worker scratch evicted by the output stream and refetched every block.
- **E2 cap**: any traffic-neutral body or stack is capped at 102.0 ms wall (8.23 GB/s); 10 GB/s needs <= 3.39 B/B
  (2.88 at 85% of peak). Model: wall_cap(B) = 102.0 x B / 4.121.
- 0.5.38 ledger (inputs/twm-LEDGER.md, Cachegrind, i9 geometry, PR #4104 open): per Open block syms 104 KiB, lit/one
  26, strips 38, **OutQ16 344 alloc / 211 payload**, FlatSlice 138, **edges 442**, bands 28, inline16 27, long 35,
  **page tape 271**, output 879. Working set ~1.43 MiB + 0.88 MiB output > the 2 MiB L3 share at ten workers.
  The 2 MiB - 16 MiB cliff is **+963.5 MB x4 of write misses** (+ a similar volume of refetch reads), led by front
  OutQ16 +192 MB, wiring edges +140, tape memset +129, memcpy (Patches flush + induced) +129, FlatSlice +101,
  put_cold_bm8 +70, wire_fwd_slow +67, FlatSliceElim +42.
- **Traffic credit rule (frozen).** A body that removes a structure is credited the cliff misses of that structure
  only if its new per-block working set plus 0.88 MiB stays under 2 MiB; partial credit proportionally to the
  removed share of the excess otherwise. The CPU value of a removed line is ~3 cycles (measured; not 9.7-14.3). The
  fault-traffic coupling (+65-158 cycles a fault per GB/s of DRAM rate, micro only) is reported separately as
  UNKNOWN-transfer upside and never counted toward the bar.

## 5. Controls (the model must order these correctly before it prices anything new)

| control | measured | model must say |
|---|---|---|
| #3940 front ranks (Pass 1 in the MTF front) | win: x4 10T 0.961 process, ~0.93 call; realised 1.16-1.29x checked 21.0 | keep, ~21-27 ms x1 |
| #3992 wide-symbol front | null on Wikidata (1.001) | ~0 |
| #4027 settled ranks | streaming-reader gains only | ~0 on decode_parallel |
| #4010 twin copies | loss: bookkeeping 71.7 vs 17.6 allowed | reject |
| #4024 | 12.4x loss | reject |
| #3993 ordered phrase column | loss | reject |
| CSP class-split page spelling | 0.9717 tier-L kernel, 1.0-3.6 ms x1 projected | sub-bar |
| P8 forward band simulation | cost-bound survivor; native 1.35-1.8x Open arena+elim+seal | reject |
| backward LF wire + reverse chase (moonshot 5) | Wikidata 1.048x control; 782,155 band crossings (5.44% of thin runs); chase_pages_rev 0.918x | reject on Wikidata; chase-reverse alone is a measured -8% chase element |
| merge unsplit runs (moonshot 4) | 1.094-1.917x (unique words 7.65x) | reject |
| construction without placeholders (moonshot 3) | 1.32-2.68x on induction+seal | reject |
| copy list from BWT | 276 ns/copy discovery floor vs 33 needed | reject |
| coalesce literal bands | 3.5-4.0 ns a removed band, 0.3-0.4 ms wall | sub-bar |
| A2 separate page tape | -2.15% Ir, -69 MB x4 cliff misses | sub-bar element |

## 6. Closure atlas (read before opening a family)

Two complete prior campaigns, plus the moonshot sessions, closed most named families. Their files are in
`inputs/` (paid inversion climb: DECISION.md s5 table; stops-a/b/c) and on `origin/claude/peaceful-hamilton-f8pwye`
`research/inversion-discovery/MANIFEST.md` (rounds R1-R9; R10 was not pushed). A family listed here is reopened only
with new evidence or an operation that escapes the stated binding cost.

| family | binding cost (scope) | reopen only if |
|---|---|---|
| route 10 GB/s on 10t_direct, fresh output | stack 8.2-9.9 GB/s at ceilings, then E2 8.23 cap | visit body >= 75-97 net; direct c >= 1.05-1.15 with >= 0.73 B/B cut; owner levers |
| per-byte traversal (move structures on psi/LF over n rows) | n hops x >= 1.3 ns | - |
| induction grammars / S-adic level 2 / RLSLP | per-band construction, rule-table L3 prices | L2/sequential forms are F2-contained |
| right-end elimination order | >= d_2 = 1,831,217 compositions (Open 1.4575x); SS >= puts | a construction outside model M |
| forward band simulation (P8), row-order prefix reuse (P10), P8 SIMD K-T | native 1.35-1.8x; gather-free kt16 1.99-2.08 ns/lookup VM | a sub-2 ns lookup or fewer lookups than 0.411 P8 |
| F2 copy parse (LZ77 records) | consumer K 42-47 cycles a record (z 5.82 M greedy) vs kill 38.6; source discovery 276 ns/copy | consumer <= 19.7 cycles a record, or fused settle < 13 ms; row-sparse decoders with <= ~10 ns non-walk resume acquisition (R10 formally open 1.64 proved vs 3.4-8.3 affordable probes) |
| chain fold (-20% steps, -18% bands) | per-strip guard mispredicts; free fold 9.06-9.79 | a near-free fold |
| Links -> Output via link decoders | m probes x cheapest 10T probe 17.80 > 15.27 room | fewer probes than m |
| link entropy / residency | Open has 0.59 L2-missing events a run | - |
| wiring variants (aliased links, dst-order DBands, backward LF wire) | Links = Q o D^-1 random on one side; band crossings 5.44% of thin runs | a ThinQ under ~128 KB a block (<= 1.1 B a retained row) |
| literal contraction / pairs / streaks | 1.5-1.9 ms net | - |
| cycle certificate without a walk | cheapest exact standalone 55.51 | contract C chained delivery |
| merge unsplit runs / fanout-1 welding | unique words 7.65x, dictionary L2 spill | - |
| output residency (evict, NT stores, role-affine order) | credits unpriced; cache model failed out of sample | i9 oracle H2 |
| cross-block reuse | 0/1,962 code-length vectors repeat | - |

## 7. Forecast form (every W-wave body)

A body file states, in this order, with formulas and the census numbers they use:

1. Signature: input -> intermediate -> output, the new types, and which shipped stages it replaces.
2. **Constructor price** (first): every pass, sort, table, guard, allocation, and its count on the train split.
3. Consumer price, including spelling, tape, edited_length, CRC tiling changes, and every per-hop table read at its
   residency.
4. Removed shipped cost (only stages in s1's lane column), net = removed - constructor - consumer delta, central and
   [lo, hi].
5. Traffic: new per-block working set (KiB), structures removed, credited cliff misses (s4 rule), B/B delta.
6. Exactness argument and the malformed-input plan (refusal/fallback points).
7. The closure-atlas row(s) it touches and why it escapes them.
8. A witness command over `tools/blocks.py` captures that reproduces the counts.

## Corrections (append-only)

- 2026-12-26 (W0, naming only, no number changes): "E2 cap" in s0, s1 and s4 is the paid inversion climb's label for
  its traffic seed (b-seed-sys-output-l3-evict, the "E2" body), not this campaign's evidence class E2 (VM timings,
  README rule 2). Read it as the **traffic cap**.
- 2026-12-26 (W1 ranker, checked by the principal against `ph:research/inversion-discovery/principal/notes.md` P11.2
  and `ph:.../rounds/R10/`; unit and note corrections, no frozen price changes):
  - s2 "LZ77 record consumer" and the s6 F2 row: P11.2 measured **K = 22.6-24.5 VM cycles a record, 42.0-47.3 ms x1
    in total** (z = 5,824,154 records, 7.2-8.1 ns a record), against R7's **38.6 ms x1** kill line. "42-47 cycles
    (8.6-9.7 ns) a record" mixes units. The F2 STOP stands under either reading.
  - s2 "removed visit" 2.17 ns includes wire_row 0.214 (pic-vocab_prices.md: chase 1.10 + visit work 0.557 +
    wire_row 0.214 + record ~0.22). A body that keeps every link wired claims at most **1.956 ns** a removed visit.
  - s2 L3 primitive 4.45 ns already includes about 3.15 MLP lanes; do not divide it by an MLP factor again.
  - s6: R10 (`rounds/R10/resume-acquisition-bound.md`) **is** on ref `ph`; "R10 was not pushed" is stale.
  - s6: the alphabet-DAG literal-contraction STOP (atlas product 2026-12-23,
    `research/permutation-product-probes/alphabet-dag-literal-contraction/`) was missing from the atlas; W1 re-entered
    it twice (return-word-quotients b3-nat, literal-regime B2, both refuted). See model/CLOSURES.md.
- 2026-12-26 (W2 ranker and rescue, accepted by the principal; no frozen price changes):
  - s6 wiring variants and pic-DECISION's "aliased Links refuted: fallback liveness": the premise is stale for the
    queue in 0.5.38 (rescue s5.2: the queue's only reader is wiring). The binding obstruction is wiring's write order
    (sequential byte-major queue reads against random-dst band writes); in-place aliasing needs dst-ordered wiring
    (closed) or a radix reorder (>= 75.7 ms x1). **Provisional**: the source-level liveness proof is W3 item S2.
  - Budgets: RSF N7's 8.99 ms x1 wide-slot spelling credit is not available to Open (pic-map_stops-c L245 KILL on
    transfer, L257 LONG-visit scope; ranker spot-check 4) and must not be deducted from any lane budget.
  - s2/s3 spelling basis: E1 reproduces Open's spelling issue + mispredict at 31.94 ms x1 (spi-consumer), so the
    rule-4 (14.8) vs cost-map (31.5) dispute is about DRAM-write hiding, which Cachegrind cannot see. It stays an
    E3-only question (destination-ledger T5); rule 4 remains the frozen central.
  - s6 F2 row: the anchored parse (sources restricted to the parse's own earlier phrase starts) has 1.154 z records
    (TRAIN 3,367,101 against greedy 2,916,970; ranker reproduced blocks 0 and 37 independently) and turns source
    discovery into a held-anchor predecessor query; the copy length is the unexamined acquisition. Bar window 14.1 ns a
    phrase on rule-4 (about 11.2 anchored).
  - s4 fault-traffic coupling (destination-ledger s8): if the measured +65-158 cycles a fault per GB/s transfers, a
    destination at 3.39 B/B gives back +4.7-14.9 ms x1 of first touch; a coupling-neutral destination needs
    <= 2.55-2.73 B/B. Never credited toward the bar; a destination risk only.
- 2026-12-26 (SPI reconciliation, waves/W2/SPI-CLOSURE.md s8; checked; no frozen price changes):
  - E1 level mapping (clarification): with `--LL=262144,4,64` the LL miss count is an **L2 miss** (served by L3 or
    DRAM). Price D1 misses that hit L2 at 1.33 (2.87 dependent), L2 misses that hit L3 at 4.45 (14.0 dependent), L3
    misses at 27.9 (87.8), streams 0.61 / 18.9 a line, LL write lines 0.61 (spi--check s2). Two independent
    checkpoints priced every level one step too cheap.
  - s4: at the frozen ~3 cycles a line the whole 2-16 MiB cliff is worth <= ~4.62 ms x1, so traffic credit cannot
    decide a body more than ~4.6 ms from the bar; credited once. The rule has no penalty side: a larger working set's
    induced cliff misses in other stages are uncharged and bounded by the same value.
  - New measured primitives (E1, W2 conventions): exact branchy two-pointer merge proper 18.0 Ir + 0.242 Bcm a run =
    1.92 ns (29.8 ms x1; a fragment of the run-graph term); per-byte LF-step spelling through run tables >= 6.65 ns a
    byte (12.0 at W2's conversion) even with free word starts; dfs2 event split: chain step 21.6 Ir (1.107 ns issue,
    11.24 all-in), other events 116.1 Ir.
