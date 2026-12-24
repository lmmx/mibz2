# R8 inventor: link-decoder-residency (R5 W6-3: B2-type residency closure for link-array decoders)

Status: FINAL (2026-12-24). Build-free (Python + numpy on the captures; one core-Lean file). Scripts and raw
outputs are in `rounds/R8/link-decoder-residency/`. Every number below is printed by `census.py` (census.out),
`agg.py` (agg.out) or `entropy.py` (entropy.jsonl).

**Verdict: IMPOSSIBILITY (scoped) for Links->Output at 10 GB/s over the link-decoder class. The residency law that
W6-3 asked for is FALSE.** The route is closed, but not by L2 residency. It is closed by the probe count times the
probe price:
- m = 26,567,581 dependent probes cost 17.80 ms even with zero misses at the cheapest cited 10T probe (0.67 ns).
- The room is 15.27 ms.

Under the one contradicted allowance that would leave room (a 1T L1-hot 0.450 ns probe), the escape is closed in
two ways:
- for explicit entries, by L1 residency: the measured minimum miss share is >= 0.455 per probe, against <= 0.142 needed;
- for compressed entries, by decode.

## Question

W6-3 (R5 RANKING) asks about Open's class: decoders that build per-row links from runs, chase them, then spell and
settle. Does every such decoder perform >= 1 L2-missing (L3-class) dependent event per maximal run, or per first
visit, once the per-block link structure exceeds the i9 L2 (256 KiB per core; 20 MiB shared L3; 10 threads)? If it
does, Links->Output (cap 28.92 ms) is closed at 10 GB/s by residency.

**How this differs from R6 identifier-io-bound (not a repeat).** R6 asked for an ideal-cache / Aggarwal-Vitter
I/O-complexity floor on the identifier sub-permutation. That model allows free reorganisation (sorting,
distribution), a fully associative cache and optimal replacement. The floor it found is <= 1.24 ms: no closure.

The premise here is different. The model is the chase itself:
- one dependent probe per retained row, at a layout fixed before the chase;
- all m probes, every row class, under Open's actual anchored 12-lane schedule;
- the i9 cache geometry (64 B lines, 4-way, 32 KiB / 256 KiB);
- the count asked for is L2-missing dependent events per maximal run and per first visit;
- residency-optimised layouts down to entropy-level compression, plus tiled (window-parked) schedules.

Non-chase strategies (sorting, distribution) are priced separately at the realised pass price, as R6's B2 did.

## Mechanism or bound (exact)

**Class LD (link decoders).** A table holds one entry per retained row of Open's R: LIMIT 16 plus the primary row,
m_b rows per block. An entry gives the successor and the word code. Any layout fixed before the chase is allowed.
The tour is read by K >= 1 chains from anchors, each a sequence of dependent probes; any replacement policy is
allowed. Spelling and settle come after the chase.

**R0. Single-visit law** (Lean `probes_distinct`; LeanBwt `tourLength_eq_totalWidth_of_singleCycle`). A single-cycle
chase probes every retained row exactly once: m probes, and no row is re-read. All cache reuse is therefore
spatial, from several rows sharing a line. There is also a layout-free remark: the tour-ordered layout has only
compulsory misses. But acquiring that layout is the chase itself (Open's code pages are exactly this layout, used by
spelling). So any residency law must be stated for layouts that do not know the tour.

**R1. Compulsory-miss law** (Lean `compulsory_misses`, `not_resident_before_first`; core Lean 4.37.1, checks clean).
Take any cache run in which only the accessed line may enter. Its misses are at least the number of distinct lines
it touches that were not initially resident. This holds for every replacement policy.
- It is attained, with zero capacity misses, whenever the touched lines fit the cache.
- Capacity therefore implies no per-run law. A per-run count is a property of layout x schedule, and is measured
  below.
- For one fixed access order, the Belady OPT column below is the exact minimum over all replacement policies, by
  Belady's theorem.

**R2. The per-run law is false, by counterexample** (section B of agg.out; 16 fresh blocks):

| decoder (layout, schedule) | table vs L2 | L2-missing chain probes per maximal run | per first visit of a thin run |
|---|---|---:|---:|
| Open's own 4 B D-order links, Open's 96-anchor / 12-lane schedule, 4-way LRU | > 256 KiB on 232/233 | 0.25-0.97 per block (largest block 41: 0.973); **x1 0.59** | max 0.993 |
| same, Belady OPT (any policy) | | 0.12-0.49; **x1 0.27** | |
| u16 Q + fences, 2 B/row, 12-lane OPT | > 256 KiB on 120/233 | 0.043-0.212; **x1 0.075** | |
| PK: 17-18-bit packed successor + code-run rank, 12-lane LRU incl. page and aux pollution | fits on 161/233 | 0.05-0.79; **x1 0.25** | |
| EF(Q) Elias-Fano queues, 7.78 bit/row + band aux | fits on 222/233 | compulsory only, **x1 0.027** | |

- **Pointwise.** P(miss | first visit of a thin run) is 0.155-0.613, against 0.041-0.259 for other visits. That is
  never 1 on any block, so B2's first-visit structure does not transfer from selects to misses.
- **Why.** B2 counts computations that gap arithmetic cannot avoid. A link decoder reads a stored successor, and
  its first visits hit lines already brought in by the copy-locality of the tour: rows at the source and target of a
  repeat are D-adjacent.

**R3. Counterexample decoders that keep the chain L2-resident, constructed exactly.**
- **PK.** The successor is stored as a ceil(log2 m_b)-bit field (17-18 bits). The code is read off the chain:
  - a code-run start bitmap (1 bit/row);
  - a u16 prefix count per 64 rows, which with a popcount gives the code-run id;
  - a u16 code per code-run (1,008-2,609 code-runs per block).

  The chain table plus aux is 182-550 KiB (census: median 234 KiB, 161/233 blocks <= 256 KiB). Chain misses are
  0.037-0.078 per probe on the 5 blocks <= 111K rows. That is compulsory plus the pollution from page stores.
- **EF.** Elias-Fano coding of the 256 increasing thin queues Q_a takes 7.68-7.86 bit/row (largest block
  220.6 KiB). Add a band-rank bitmap and the band offsets. The chain is then L2-resident on 222/233 blocks; every
  step pays one select.

**R4. Tiling the tour into L2-sized windows with parked lanes (TC(K, W)) is strictly worse.** The schedule is exact:
- K contiguous D-windows;
- W anchors as in Open;
- one FIFO of parked lanes per window, sweeping windows in order.

The dependent chain touches only the active window. But the parked-lane order destroys the tour's temporal locality:
- 4-way LRU 256 KiB chain misses rise above the natural order on 16/16 blocks (x1 0.365 at K2 W8192, 0.450 at K2
  W1024, against 0.337 for Open's schedule and 0.271 for one lane);
- switches cost 0.38-0.79 per step;
- reloading whole slices costs 86-14,469 B/step;
- touched lines run 0.37-0.99 per step;
- W = 8192 needs 512 KiB of lane page tails, which cannot be resident.

**R5. Links->Output at 10 GB/s, a two-part closure.**

Room = cap 28.92 - CRC 10.09 - stores 3.56 = 15.27 ms. That is 0.575 ns per retained row, with spelling charged
at zero.

- **(a) Probe floor, residency-free.** Every body that determines the tour from Open's links does one of two things:
  - it probes all m rows, giving >= m x 0.67 (rand_hop_mlp_open_l1, 10T, i9p:4954) = **17.80 ms > 15.27**;
  - or it uses distribution / sort-based list ranking, giving >= one realised pass of m x 2.9 ns (radix_pass_4b,
    i9p:5111) = 77.05 ms.

  A body that reads fewer than m links must copy, and resume after each copy. That is R5 parse-vs-ranks frame L:
  with B2, crossings + steps >= r - 1, and the consistent LB is 29.5-29.9 ms > 28.92 even at L1 prices.
- **(b) The residency question in the only frame where (a) leaves room.** That frame is CA-k4: the probe is priced at
  chase_k4 0.450, a 1T catalogue row on a small L1-hot set (prices.md s5). It gives 11.96 ms and leaves 3.31 ms.
  - This needs an L1 (32 KiB) miss share f1 <= 0.142 per probe, even with f2 = 0 and spelling free.
  - Explicit entries need >= 16 bits (min m_b 65,112) and have measured minimum f1 >= 0.455 (2 B, 12-lane OPT, x1).
  - Compressed entries pass residency only at 0.5 B/row under OPT (f1 0.134, inconsistent one-lane 0.086). They
    then need a decode of <= 0.063-0.080 ns/row, which is less than the cheapest cited bit-op (pdep 0.443/word).
    Sub-1 B forms are byte-alphabet selects (H1(L_R) 3.32 bit/row; rank512 5.07).

## Exactness

- **The counterexample decoders are exact**, by construction:
  - PK and EF are lossless re-encodings of Open's links (successor = next Q_a entry; code = Open's code via
    code-runs, i.e. maximal D-intervals of equal word);
  - TC runs Open's own segments, each lane writing its own page, stitched by the same follower chain.
- **Validation.** sim_links.py asserts:
  - the tour starts at p with t = 0;
  - the 12-lane schedule visits every row exactly once;
  - TC makes exactly m steps;
  - 3,000 random first returns per block are checked by walking psi from L alone (no oracle).
- **Primary row.** root = mark = D(p); anchors sit at D-ranks (mark + i*m/W) mod m (out_tail_tour.rs:979).
- **Multi-cycle, periodic or malformed L (crafted psi cycles with a matching CRC).** Every LD variant keeps Open's
  sentinel scheme. A lane ends only at a sentinel, so cycles without anchors are never entered (taken < m), and a
  cycle not containing root breaks trace_cycle. Both route to the generic walk from the primary row (RetryFromRuns),
  so output and errors equal the reference walk.
  - Periodic T = u^k is the R1 gcd contract or that fallback; there are 0 periodic blocks in the corpus.
- **RLE1 seams and CRC.** These are unchanged: spelling and the fused settle follow the chase as in Open (seams cross
  words, pages and lanes). The ledger charges CRC 10.09 and stores 3.56 as necessary floors.
- **Oracle use.** sa (through `tour`) gives the time order a chase produces, and T gives word contents for code-runs
  and word classes. Both are used for counting only; no decoder consumes them.
- **Laws.** R0 and R1 are Lean-checked (`lean/Residency.lean`). R2-R5 are measured on 16 blocks with exact
  schedules. OPT is exact per order by Belady's theorem.
- **Scope of "measured".** Layouts are row-monotone: D- or I-rank times entry size, for e in {0.5, 1, 2, 2.25, 3.5,
  4} B, plus PK and TC. The time-order layout is excluded because it is the chase's own output.

## Counts

**Blocks.** 16 fresh blocks, none used by the R5 ranker, R5 parse-vs-ranks, R6, R1 visit-lower-bound or P11 ids24.
- Fit: 3, 5, 41, 49, 54, 128, 166, 173.
- Held-out: 221, 266, 275, 339, 375, 387, 395, 405.
- Strata m_b 80.7K-231.6K; 41 is the corpus maximum.
- Block 9 is used only to reproduce sim_b2 (D4 one-lane LRU 256K 0.200854 = sim_b2.jsonl).

**x1 extrapolation.** Values are interpolated in m_b over the 16 blocks and applied to all 233 block m_b values
(block-costs.tsv). They are labelled interpolated.

**Calibration.** Open D4, 12 lanes, x1: 0.876 / 0.337 misses per probe. That is 0.378 / 0.146 per line access
(2.316 accesses/row, R2 C2 footprint-233), against the i9 projector's 0.376 / 0.150 (i9f:56-57).

**Census of all 233 blocks** (census.out; KiB):

| table | median | p90 | max | > 256 KiB | > 32 KiB |
|---|---:|---:|---:|---:|---:|
| Open 4 B links | 398.4 | 659.8 | 904.7 | 232 | 233 |
| packed successor, ceil(log2 m_b) bits | 211.6 | 371.1 | 508.9 | 52 | 233 |
| explicit successor + code | 349.7 | 603.7 | 848.1 | 230 | 233 |
| u16 Q + 16 B per band | 256.8 | 388.5 | 523.3 | 120 | 233 |
| PK (+ code-run bitmap, prefix, codes) | 234.3 | 404.8 | 553.1 | 72 | 233 |
| EF(Q) 7.86 bit + band aux | 142.2 | 218.0 | 293.0 | 11 | 233 |
| L_R + 16 B per band | 156.0 | 218.9 | 298.3 | 13 | 233 |
| run records 2 B (Runs->Output input) | 119.4 | 202.8 | 361.8 | 6 | 233 |

- m_b: median 101,980; p90 168,896; max 231,600; min 65,112.
- L2 at median m_b holds 2.57 B/row; L1 holds 0.32 B/row. L1 fits nothing on any block.

**x1 miss fractions per probe** (agg.out section C; 4-way LRU / fully associative OPT):

| layout, schedule | LRU 32K | LRU 256K | OPT 32K | OPT 256K | LRU256 per run | OPT256 per run |
|---|---:|---:|---:|---:|---:|---:|
| Open D4, Open's 12 lanes | 0.876 | 0.337 | 0.576 | 0.153 | 0.592 | 0.269 |
| Open D4, one lane | 0.666 | 0.271 | 0.465 | 0.126 | 0.476 | 0.221 |
| 3.5 B succ+code, one lane | 0.650 | 0.216 | 0.444 | 0.100 | 0.379 | 0.175 |
| 2.25 B packed, 12 lanes | 0.807 | 0.097 | 0.477 | 0.053 | 0.170 | 0.093 |
| 2 B (u16 Q + fences), 12 lanes | 0.788 | 0.074 | 0.455 | 0.043 | 0.130 | 0.075 |
| 1 B (= EF(Q)), 12 lanes | 0.636 | 0.016 | 0.307 | 0.016 | 0.027 | 0.027 |
| 0.5 B (~ H1(L_R)), 12 lanes | 0.359 | 0.008 | 0.134 | 0.008 | 0.014 | 0.014 |
| PK chain loads (with aux and page traffic), 12 lanes | 0.888 | 0.143 | | | 0.251 | |

**Word classes** (16 blocks): literal 0.825, short 0.115, long 0.060 of m. Long visits x1: 1,707,792
(block-costs.tsv).

**Compressed sizes** (entropy.jsonl, m-weighted): EF(Q) 7.776, H0(L_R) 5.219, H1(L_R) 3.323 bit/row.

**TC.** Exact schedules for (K, W) in {2, 4, 8} x {96, 1024, 8192} on every block, and exact LRU of the tiled order
for (2, 1024), (2, 8192) and (4, 8192); per-block rows in agg.out section F.

## Charged budget

**Prices** (map/prices.md rows):
- rand_hop_mlp_open_l1/l2/l3 0.67 / 1.33 / 4.45 (10T, i9p:4954/4961/4968);
- chase_k4 0.450 (s5 catalogue, 1T; CA-k4);
- Open chase stage 1.390 (10T, i9f:56-58);
- radix_pass_4b 2.9 (i9p:5111);
- pdep_bmi2 0.443/word, sel64_ref 0.745/word, rank512 5.07/query (s5);
- word_copy_le16 0.52 (i9p:4975), chunk32 0.017/B (i9p:4989);
- Links->Output cap 28.92 (s2); floors CRC 10.09 and stores 3.56 (holes-output part2).

**Conditional allowances, labelled:**
- CA-k4: a 1T L1-hot probe price used in a 10T route.
- CAL: misses priced per line access, i.e. divided by 2.316. This is favourable and matches the measured chase
  stage. The sheet's per-probe premia are the upper column.
- OPT: Belady replacement, which is unrealisable online.
- SPELL0: spelling free beyond the stores floor (short visits would add 1.18 ms; long visits at the measured
  9.43 ns would add 16.10).
- FENCE0: u16 fence decode free for the 2 B layout.
- UOP: 0.0391 (R5 N2, DERIVED) / 0.0513 (R4) ns per uop, ESTIMATE.
- Realisation: the probe term needs no P9.3 factor, because a chase hop is what rand_hop_mlp measures (as R6 B1).
  No VM timing is used.

**Links->Output 10 GB/s ledger** (x1 ms; body = chase + decode, spelling free; room 15.27):

| body | frame | body ms | vs room |
|---|---|---:|---:|
| any full-link reader, zero misses | cited 10T 0.67 | 17.80 | **-2.53** |
| non-chase full-link reader, one radix pass | cited | 77.05 | -61.78 |
| Open D4 12 lanes LRU | CA-k4 + CAL | 32.87 | -17.60 |
| 2 B explicit, 12 lanes, OPT (narrowest line) | CA-k4 + CAL + OPT + FENCE0 | **18.08** | **-2.81** |
| 2 B explicit, 12 lanes, OPT | cited 10T, per probe | 29.32 | -14.05 |
| 2.25 B packed, 12 lanes, OPT | CA-k4 + CAL + OPT | 18.66 | -3.39 |
| EF(Q) 1 B, 12 lanes, OPT, decode pdep 0.443 | CA-k4 + CAL + OPT | 27.38 | -12.11 |
| EF(Q) 1 B, decode sel64_ref 0.745 | CA-k4 + CAL + OPT | 35.40 | -20.13 |
| 0.5 B (H1-level), 12 lanes, OPT, decode pdep (understated) | CA-k4 + CAL + OPT | 25.36 | -10.09 |
| 0.5 B, decode rank512 5.07 | CA-k4 + CAL + OPT | 148.29 | -133.02 |
| 0.5 B, one lane, OPT (inconsistent with MLP prices), decode pdep | CA-k4 + CAL + OPT | 24.88 | -9.61 |

Every line is closed. With all allowances at once, the narrowest is -2.81 ms.

**Residency lever on Open's own chase** (Runs->Output constant factor, Open-internal; agg.out section E). Replacing
Open's 4 B links by PK cuts the x1 L2 chain misses from 0.337 to 0.143 per probe.
- Gross saving: 6.86 ms (CAL) to 15.89 ms (sheet premia). The full-L2-residency gross is 12.07 ms, the same as
  R5 #18's <= 12.1.
- Paid construction: +9 uops/row on chase and code (9.35-12.27 ms) plus packed wiring of +3 uops/row
  (3.12-4.09 ms).
- **Net -9.50 .. +3.42 ms x1**: below the 8.05 bar at its best end. STOP.
- TC is dominated (more misses plus switches). Interleaving more chains only raises misses (one lane 0.271, 12
  lanes 0.337); its value is MLP, which is already in the price rows.

## Verdict

**IMPOSSIBILITY (scoped).**
- **Scope:** Links->Output at 10 GB/s, pf, for every decoder that determines the tour from Open's links:
  - by dependent probes, in any layout and any schedule, at cited 10T prices;
  - by distribution / sorting;
  - the CA-k4 escape is closed for row-monotone layouts at 0.5-4 B/row under Open's anchored schedule or one lane,
    with any replacement policy.
- **Not covered:** readers of fewer than m links are copy decoders, closed separately by R5 frame L.

1. **The W6-3 residency law is false.** No decoder in the class needs >= 1 L2-missing dependent event per maximal
   run or per first visit, even when its link table exceeds L2.
   - Open's own layout averages 0.59 per run at x1 (0.27 under OPT; at most 0.973 on the largest block).
   - P(miss | first visit) is <= 0.61.
   - PK and EF make the chain L2-resident on 161 and 222 of 233 blocks respectively, with exact constructions.
   - Capacity alone implies only the compulsory law (Lean R1).
2. **Links->Output at 10 GB/s is closed anyway, by probe count x price, not by residency.** m probes at the
   cheapest cited 10T probe cost 17.80 > 15.27 with zero misses.
   - In the CA-k4 frame, L1 residency closes explicit layouts (f1 >= 0.455 against <= 0.142 needed; narrowest line
     -2.81 ms with OPT, CAL and spelling free).
   - Decode closes compressed layouts (they need <= 0.08 ns/row, against pdep 0.443).
   - This agrees with R1's floor arithmetic (m x chase floor 0.9326 = 24.8) and R6's chain-follower result, and
     extends both to residency-optimised and compressed layouts.
3. **No open layout remains at 10 GB/s.** The best residency layout, PK on Open's chase, is a constant-factor
   Open-internal lever. Its net is -9.5..+3.4 ms after paid uops and wiring: STOP. It is data for the W6-2 / typed-hole
   bundle, not a lane item.
4. Runs->Output remains the only frame with 10 GB/s room. This round does not change that.

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R8/link-decoder-residency
python3 census.py > census.out                                                   # all 233 blocks, tsv only, < 1 s
timeout 170 python3 -B sim_links.py 9 > calib9.jsonl                             # calibration vs sim_b2 (block 9), ~3 s
timeout 170 python3 -B sim_links.py 49 128 173 41 339 221 266 387 > sim.jsonl    # ~33 s (oracle sa for time order only)
timeout 170 python3 -B sim_links.py 3 5 54 166 395 275 405 375 > sim_ext.jsonl   # ~31 s
timeout 170 python3 -B entropy.py 49 128 173 41 339 221 266 387 > entropy.jsonl
timeout 170 python3 -B entropy.py 3 5 54 166 395 275 405 375 >> entropy.jsonl    # ~1 s per block
python3 agg.py > agg.out                                                         # law tables, x1, ledger, PK, TC
$HOME/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean lean/Residency.lean   # silent = checked
```
Inputs:
- captures via tools/blocks.py;
- research/cost-map/results/block-costs.tsv;
- data/wikidata/manifest.tsv;
- map/prices.md rows as cited (pins master 9792490c, cost map 0.5.35).
