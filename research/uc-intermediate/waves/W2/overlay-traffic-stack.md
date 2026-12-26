# W2 · overlay-traffic-stack: zero-uop, worker-lived overlays against the traffic cap (seed S5)

Worker file, wave W2. Inventor role: TRAIN (x1 ord < 117) and distinct DEV (ord % 50 == 0) only. **HELD was never
read.** Scripts and outputs are in `waves/W2/overlay-traffic-stack/` (paths below are relative to it unless stated).

## 0. Verdict in brief

- **STOP (family): worker-lived overlays alone cannot lift the traffic cap under the frozen rule.**
  - The destination needs ≤ 3.39 B/B. 0.5.35 measured 4.121; the MODEL s6 "route 10 GB/s" row asks for a cut of at
    least 0.73 B/B.
  - Best hazard-free worker-lived stack, A2 + O1 + O2 + O3: **3.609 B/B** [3.582, 3.636], a cut of 0.512.
  - Adding O4 (Huffman symbols in dead `edges`, with a re-decode fallback): **3.416** [3.374, 3.457], a cut of 0.705.
  - The interval-graph floor shows no worker-lived layout can do better. With wiring's live set binding on 99/117
    blocks, the frozen B/B at the floor is **3.416** (with O4's recompute) or **3.606** (symbols kept live). The
    stacks are 13.5 and 10.6 KiB above the floor.
- **Only a Buffer-lived element crosses the cap.** QueueTape (W1 C) on the hazard-free stack reaches **3.354**
  [3.324, 3.384], which puts the frozen-rule traffic cap at 83.0 ms wall, against the 83.88 ms destination. With O4
  as well it reaches **3.147** [3.101, 3.192].
- **QueueTape's counter-cost, now quantified.** In the replay its increment is −0.22 to −0.40 B/B at 1.5–2 MiB of
  effective capacity. It becomes **+0.11 to +0.135 B/B once the worker set fits** (≥ 4 MiB). Analytically:
  +3,502 queue lines − 2,579 tape lines = +923 lines a block = +0.131 B/B. It also forfeits the queue's 148.4 MB x4
  share of the front cliff (0.354 B/B) to any later body that would make the worker set fit.
- **CPU is sub-bar for every body**, at +0.2 to +0.7 ms x1 net central against the 9.80 bar. That is the 3-cycle
  value of credited lines plus the deleted strips copy.
- **Distinct DEV: 0/60 blocks fit under any worker-lived stack**, and none fits at the floor (1,899 KiB). Even with
  QueueTape only 2/60 fit. Distinct needs a decode change to the queue or links.

## 1. Inputs read, and the closure rows and STOPs this angle touches, with their exact assumptions

- `model/MODEL.md` s1–s7 and the Corrections, in particular:
  - **s4.** Traffic 4.121 B/B; cap 102.0 ms wall (wall_cap(B) = 102.0 × B / 4.121); destination ≤ 3.39 B/B.
  - **s4 WS list.** syms 104, lit/one 26, strips 38, OutQ16 344 alloc / 211 payload, FlatSlice 138, edges 442,
    bands 28, inline16 27, long 35, page tape 271, output 879 KiB. The Huffman LUTs are **not** in the list.
  - **s4 frozen traffic-credit rule.** Full credit if the new WS + 0.88 MiB < 2 MiB, otherwise
    f = min(1, removed / excess) per block, apportioned by size. CPU value 3 cycles a credited line. The
    fault–traffic coupling is UNKNOWN-transfer and never counted.
  - **s5.** A2, the separate page tape: −2.15% Ir, −69 MB x4 cliff misses, a sub-bar element.
  - **s6 closure rows touched.**
    - *output residency (evict, NT stores, role-affine order).* Binding: "credits unpriced; cache model failed out
      of sample". Reopen: i9 oracle H2. This angle does not touch output residency, and it uses its own replay only
      for attribution splits and signs, never for the verdict (§4).
    - *wiring variants.* Binding: "Links = Q ∘ D⁻¹ random on one side". Reopen: "a ThinQ under ~128 KB a block".
      No overlay here shrinks the queue, so the row stands. The floor of §3.4 is the same fact seen as residency:
      the queue and the links are co-live at wiring.
    - *link entropy / residency.* Open has 0.59 L2-missing events a run. Untouched.
    - *route 10 GB/s on 10t_direct.* Reopen: "direct c ≥ 1.05–1.15 with ≥ 0.73 B/B cut; owner levers". The 0.73
      cut is met only by the QueueTape compositions (0.767, 0.974).
- **Prior inversion-climb STOPs** (`model/inputs/`).
  - *pic-DECISION wiring row and pic-vocab_lessons-R1 "fallback liveness".*
    - Assumption: "a buffer is not dead while any fallback or refusal path can still read it (capture can refuse
      after wiring, so Runs stay live)".
    - Reopen: "aliasing after moving the refusal earlier".
    - This binds O4. The Huffman symbols are read by the R1 fallback `runs::front_compact(&b, …)`
      (`src/placed/contiguous.rs:172`) after any `try_program_ranks` refusal, so they are live until the plan
      returns.
    - O4 escapes with a different operation: recompute (re-decode the block's Huffman stream on a late refusal)
      instead of keeping the buffer alive, and it charges the recompute.
    - O1, O2, O3 and QueueTape were checked against every fallback path (§3.1).
  - *L42 / L45 / L83 / L93 (A6b footprint and edges-overlaid AoS)* (`pic-map_stops-a.md:370-426`).
    - L45: "safe Rust cannot reinterpret `&[u32]` as `&[NodeLinks]`; overlay needs unsafe".
    - L83 STOPped on the RSS rule, +510 KiB lazy/1. L93 STOPped on 1.010 point bars at corpora with 0 Open blocks.
    - What binds here is the typed-view obstruction (O3 and O4 need u64 and u8 views of `edges`) and RSS growth: an
      overlay must not resize-zero-fill a virtual extension.
  - *L63 delivery-l3-working-set.* A ready-queue cap saves ≤ 2.9% of 10W wall. It is about delivery buffers, not
    the per-block worker set; no overlap.
- **0.5.38 Cachegrind ledger** (`model/inputs/twm-LEDGER.md`, one worker, i9 geometry). Per-function
  2 MiB − 16 MiB DLmw cliff, x4 MB:

  | function | cliff |
  |---|---:|
  | front | 192.02 |
  | wire_fwd_edges_aa | 139.86 |
  | memset (Program::record tape) | 129.15 |
  | memcpy (Patches flush syms + strips copy + spelling) | 129.05 |
  | induced | 101.00 |
  | put_cold_bm8 | 69.64 |
  | wire_fwd_slow | 67.06 |
  | FlatSliceElim | 42.43 |
  | chase stores | 33.89 |
  | bitmaps | 23.65 |
  | fill_lut | 21.18 |
  | **total** | **963.5** |

  Variants: A2 measured −267.9 K DLmw x1 (−68.6 MB x4, −1,150 lines an Open block). C_nostrip and the chunk shrinks
  B1–B3 were rejected.
- **W1** `waves/W1/compressed-permutations-residency.md` and its `ws_ledger.py`.
  - QC-B: 3.294 B/B, but only with a per-hop decode.
  - QueueTape (body C): +0.2 [−0.4, +0.8] ms x1; −0.336 B/B over 0.5.38 and −0.194 over A2; WS 1,166.2 KiB,
    88/117 blocks fit.
  - W1's Open WS reproduces here: 1,432.7 KiB alloc (6/117 fit), 1,293.7 touched (41/117).
- **`map/open-route.md`** §2.5–2.9 (who reads the queue, capture, record, what the plan leaves behind) and §3 (the
  data-structure inventory). Re-checked in source:
  - `contiguous.rs:140-182`: the plan cascade, with the R1 fallback at :172.
  - `open.rs:752`: `construct_ranks` refuses `wide(ns)`.
  - `endpoint.rs:633-645`: `nodes_most = 3ns + 3`; `wide ⇔ nodes_most > 65,536`.
  - `out_scratch_flat.rs:53-60`: FlatSlice `limit = min(len − 32, 512 KiB)`, refuse if < 4,096, init `v[..256]`.
  - `out_scratch_flat.rs:465-516`: the Program arena is a header of 5ns words plus `4·most` words.
  - `runs/ranks.rs:430-442`: `strip!` already refuses at `strip_end`.

## 2. Method

1. **Per-block sizes (E0)** come from `params.py`.
   - x1 TRAIN rows come from the cost map (`research/cost-map/results/block-costs.tsv`) and W1's `qc_train.tsv`.
   - Distinct DEV rows come from W1's exact elimination replay (`waves/W1/short-context-blocks/out/replay-distinct-dev.jsonl`)
     plus the captures:
     - S = runs + Σ floor(log2 run length), EOB excluded;
     - queue chunks from `thin` at 1,008 ranks a chunk;
     - pages from the 96-anchor tour;
     - RLE1 length from T.
   - Check: `python3 -B params.py validate 0 37 90` reproduces the cost map exactly (S 89,729 / 101,821 / 199,397;
     chunks 150 / 151 / 290; queue lines 2,922 / 2,941 / 7,101; pages 394 / 402 / 914).
2. **Frozen ledger (the decision instrument)** is `ledger.py`.
   - It uses W1's structure list, KiB formulas and alloc/touched conventions, with exact byte placements for each
     overlay in `edges`.
   - Alloc = the block's own required extent; touched = the union of touched intervals.
   - Credits follow the MODEL s4 rule exactly. A2's measured 68.6 MB is in every stack.
3. **Replay (E1-modelled; attribution and signs only)** is `lru/` (Rust, safe) plus `model.py`.
   - The model generates per-block access streams of the shipped structures, by stage, with an exact-stack-distance
     LRU (fully associative, 12 capacities) and 16-way set-associative with random 4 KiB frames at 2 and 16 MiB.
   - `1w` reproduces the ledger's one-worker run. That includes the 0.5.38 tape memset on blocks preceded by a small
     block, and the dictionary Vecs alternating between two sets at `Program::capture`'s swap.
   - `10w` gives each Plan a cold recycled Buffer. Each Finish reads another block's cold Buffer.
4. **Calibration (E1, `calib.py`, `out/calib.txt`).** Model and ledger cliff per Open block, in lines:

   | function | ledger | model FA | model SA |
   |---|---:|---:|---:|
   | front | 3,219 | 2,214 | 2,986 |
   | wire | 3,469 | 3,614 | 2,912 |
   | memset | 2,165 | 3,215 | 3,094 |
   | memcpy | 2,163 | 1,995 | 1,816 |
   | induced | 1,693 | 1,097 | 1,537 |
   | flat | 1,879 | 1,964 | 1,394 |
   | chase | 568 | 430 | 444 |
   | bitmaps | 396 | 388 | 311 |
   | fill_lut | 355 | 325 | 250 |
   | **listed sum** | **15,908** | 15,241 (0.96) | 14,743 (0.93) |

   - **Known biases.**
     - The memset is overstated 1.43–1.49×.
     - The A2 control at 2 MiB is −2,839 (FA) / −2,360 (SA) lines against the measured −1,150, so the model
       overstates residency deltas at a nominal 2 MiB by 2.0–2.5×.
     - The 1w A2 delta matches the measurement at an **effective capacity of ~1.5 MiB**: −0.159 B/B at 1,536 KiB
       against the measured −0.164.
     - The ledger's absolute non-output misses (17,023 a block) match at ~1.9 MiB.
   - Hence the replay is used **only** for two things: splitting multi-structure functions into structure shares
     (front: queue 0.773 / strips 0.190; memcpy: syms 0.652 / spelling 0.261, the FA–SA mean), and the sign and
     size of QueueTape's counter-cost.
   - Its absolute 10w levels are not anchored. 0.5.38's 10w traffic per structure is unmeasured.
5. **Cliff attribution used by the frozen credit (x4 MB).**
   - flat = put_cold_bm8 + FlatSliceElim = 112.07
   - lit/one = bitmaps = 23.65
   - strips = front × 0.190 = 36.5, with an FA/SA range of 0.259 / 0.121
   - syms = memcpy × 0.652 = 84.2, range 0.701 / 0.603
   - tape after A2 (QueueTape's structure) = 163.04 − 68.6 = 94.44
   - LUT (sensitivity only) = fill_lut 21.18
   - B/B = 2 × MB / 838.8. CPU value = 3 cycles at 4.85 GHz: **ms x1 = MB x4 × 10⁶ / 64 / 4 × 3 / 4.85·10⁶ =
     MB x4 × 0.002416**.

## 3. Invariants and counts

### 3.1 Lifetimes (route map §2–3, verified in source) and every fallback reader

Stages: H Huffman → BM bitmaps → F front → C1 strips copy → C2 arena build → C3 elimination → C5 seal → W wiring →
E edited_length → R record and chase | X Finish/emit (in-order, often on another worker).

| structure | x1 TRAIN mean KiB | distinct DEV mean | live | readers on every path, fallbacks included | owner |
|---|---:|---:|---|---|---|
| Huffman LUTs (written part) | 22.0 | 22.0 | H | Huffman only | worker (ScanScratch) |
| syms (SymBuf) | 103.7 | 176.8 | H..F, **and until the plan returns** | bitmaps, front; **R1 `front_compact(&b)` after any refusal** (`contiguous.rs:172`) | worker |
| lit/one | 26.0 | 44.2 | BM..F | front, `strip_runs` | worker |
| r.strips | 37.6 | 40.1 | F..C1 | C1 copy into `edges[..3ns]` only | worker |
| queue (s.rle head) | 340.8 alloc / 225.4 touched | 537.1 / 406.5 | F..W | `wire_fwd_edges_aa` only (map §2.5, `open.rs:2273`) | worker |
| spill + cuts | 4.0 (+ cuts re-zero) | 4.0 | F..W | wiring refill | worker |
| edges, strips + image | 12·ns + 8·ns B | | C1..C2 | arena build | worker |
| edges, arena (≤ 17ns + 12 words) | 181.1 used | 207.3 | C2..C5 | elimination, assign_bottom, seal | worker |
| FlatSlice (s.rle[used·2048..]) | 134.8 | 114.8 | C3..C5 | seal (its last reader); not edited_length, chase or any fallback | worker |
| bands | 26.6 | 43.0 | C5..W | wiring | worker |
| links `edges[..m]` | 435.4 | 790.9 | W..R | edited_length, chase | worker |
| dictionary (inline16, lens, spelling) | 57.4 | 78.5 | C5..X | edited_length, emit | swapped into the Program at capture: Buffer |
| page tape | 266.5 alloc / 242.8 written | 444.2 / 420.1 | R..X | emit | Buffer |

- **New invariant: the Huffman symbols are never dead before the plan returns.** On the ranks route, a refusal
  anywhere in `try_program_ranks` (arena, FlatSlice, wide, capture, edited_length, record) reaches `front_compact(&b,
  …)`, which re-reads all S symbols.
  - Overlaying them is therefore a liveness violation unless the fallback re-decodes. That re-decode is O4's charged
    escape.
  - Refusals before C2 are hazard-free: nothing has overwritten the symbols' `edges` span yet.
- **FlatSlice is disjoint in lifetime from the links and in space from the arena.** The Program arena is a 5ns-word
  header plus 4 × `nodes_most(ns)` = 12ns + 12 words: 17ns + 12 words in all. The long-dedup table is at
  `edges[0..1024]` when the header ≥ 1,024 words, else in the 4 KiB after the arena.
  - So `edges[al((17ns + 12)·4 + 4096·[5ns < 1024]) ..]` is dead from C1 to W.
  - The seal is the FlatSlice's last reader. Wiring's link stores begin after it.
  - The fused seal-wire route (`atlas-fused-seal-wire`, off by default) would break this, so O1 is compiled out
    under it.
- **The queue's sole reader** is wiring (W1 invariant, re-verified). The page tape's first write (R) follows wiring's
  last queue read.
- **0.5.38 zero-fill law.** The page-tape memset happens on the Open blocks preceded in file order by a small
  non-Open block, through the `Buffer.pre ↔ s.ll` swap on the column route: **96/117 TRAIN (82%)**. This matches the
  ledger's 50.85 MB one-worker zero fill. A2 removes it.
  - Witness: `python3 -B -c "import model as M; sb=M.small_before('x1'); P=M.rd(M.PARAMS['x1']); print(sum(sb(p['ord']) for p in P), len(P))"` → `96 117`.
- **The 10w finish reads ~0.31 MiB a block of another Buffer** (tape plus dictionary). The one-worker ledger never
  sees this, and the frozen rule does not charge it.

### 3.2 The overlay bodies, with exact placements (`ledger.py: edges_layout`)

| key | overlay | placement | lifetime proof |
|---|---|---|---|
| O1 | FlatEdges | FlatSlice at `edges` byte fs = al((17ns+12)·4 [+4096 if 5ns < 1024]) | §3.1 disjointness |
| O2 | StripsDirect | the front's `strip!` writes go straight to `edges[0..3ns)` words; `strip_end` = min(shipped cap, 3·21,844 words) = 262,128 B | the C1 copy wrote the same bytes there; for ns > 21,844 shipped refuses at `open.rs:752` (`wide`), so the earlier `strip!` refusal gives the same R1 outcome |
| O3 | LitOneInEdges | lit/one as u64 at byte 262,144 (after the strip cap); 2·al64(lb), lb = (S/64 + 3)·8 | live BM..F; at F `edges` holds only strips below 262,144 |
| O4 | SymsInEdges | symbols at 262,144 and lit/one after them (S is known before BM). The ledger places lit/one first; the extent is the same | live H..F; overwritten at C2/W; **R1 must re-decode** |
| O5 | LUT in dead edges | the 22 KiB written LUT part in `edges[0..22 KiB)`, overwritten by strips at F | live H only |
| QT | QueueTape (W1 C) | queue in the Program tape span; tape laid downward from max(al512(used·2048), pages·512) | sole-reader invariant |

- Max ns is 4,913 on TRAIN and 6,174 on DEV, so O2's cap fires on 0/117 and 0/60 blocks.
- Edges growth beyond each block's own need (`out/edges-growth.txt`):
  - x1, O1: 43/117 blocks, mean +14.9 KiB, max +151.4 KiB.
  - x1, O1–O4: 57/117 blocks, mean +18.0 KiB.
  - Distinct: 1/60 blocks, mean +2.4 KiB.
- FlatSlice start: mean 213.2 KiB (x1), 227.2 (distinct). Used span: mean 134.8, max 245.9 KiB.

### 3.3 Frozen-rule ledger (x1 TRAIN, 117 blocks; `out/ledger.txt`)

| stack | WS alloc KiB | fit (alloc) | WS touched | fit (touched) | credited MB x4 (incl. A2 68.6) | B/B, central [FA-attr, SA-attr; touched basis] |
|---|---:|---:|---:|---:|---:|---|
| 0.5.38 layout (traffic 4.121 measured on 0.5.35) | 1,432.7 | 6 | 1,293.7 | 41 | 0 | 4.121 |
| A2 | 1,432.7 | 6 | 1,293.7 | 41 | 68.6 | 3.957 |
| A2+O1 | 1,312.8 | 41 | 1,173.7 | 89 | 150.2 | 3.763 [3.763, 3.763; 3.721] |
| A2+O1+O2 | 1,275.1 | 60 | 1,136.1 | 93 | 191.4 | 3.665 [3.639, 3.691; 3.640] |
| **A2+O1+O2+O3** (best hazard-free worker-lived) | 1,249.4 | 73 | 1,110.4 | 93 | 214.9 | **3.609** [3.582, 3.636; 3.592] |
| **A2+O1+O2+O3+O4** (best worker-lived) | 1,148.6 | 93 | 1,009.6 | 94 | 295.7 | **3.416** [3.374, 3.457; 3.400] |
| A2+O1+O3 (no strip) | 1,286.8 | 52 | 1,147.8 | 93 | 174.0 | 3.706 |
| A2+O1+O3+O4 (no strip) | 1,183.1 | 88 | 1,044.1 | 94 | 259.4 | 3.502 |
| A2+QT (W1 C, reproduced) | 1,166.2 | 88 | 1,068.3 | 98 | 150.1 | 3.763 |
| A2+O1+QT | 1,046.3 | 94 | 948.4 | 103 | 261.3 | 3.498 |
| **A2+O1+O2+O3+QT** | 983.0 | 100 | 885.0 | 104 | 321.7 | **3.354** [3.324, 3.384; 3.347] |
| **A2+O1+O2+O3+O4+QT** | 882.2 | 104 | 784.2 | 107 | 408.7 | **3.147** [3.101, 3.192; 3.136] |

- QT over A2 reproduces W1 C: tape 81.5 MB at f 0.863.
- **Sensitivity, outside the frozen WS convention: the LUT counted in WS (+22 KiB).** O5 is credited fill_lut at f:

  | stack | B/B, central [FA-attr, SA-attr] |
  |---|---|
  | A2+O1+O2+O3+O4+O5 | 3.369 [3.327, 3.411] |
  | A2+O1+O2+O3+O5 | 3.564 |
  | A2+O1+O2+O3+O5+QT | 3.305 |
  | A2+O1+O2+O3+O4+O5+QT | 3.097 |

  The worker-lived crossing at 3.369 needs both the convention extension and the O4 recompute. Its attribution band
  straddles 3.39, so it is not counted.

### 3.4 The floor: no worker-lived layout can do better (`floor.py`, `floor_credit.py`, `residue.py`)

- **Definition.** With disjoint-lifetime overlays and no other change, the worker set cannot be smaller than the
  most worker-lived bytes simultaneously live at any stage. The Buffer-lived tape and dictionary are added as in the
  frozen WS.
- Stage live sets:

  | stage | live set |
  |---|---|
  | H | S + 22 |
  | BM | S + lit/one |
  | F | S + lit/one + queue + strips + spill |
  | C1 | queue + 2·strips + spill |
  | C3 | queue + arena + flat + spill |
  | C5 | queue + arena + flat + bands + spill |
  | W | queue + bands + links + spill |
  | R | links |

  In the strict regime, S is also live at every stage up to plan return.
- Floor results (x1 TRAIN):

  | regime | floor WS (alloc) | fit | binding stage | best stack | frozen B/B at the floor |
  |---|---:|---:|---|---:|---:|
  | O4 recompute (S dies after F) | 1,135.1 | 93/117 | **W 99, C5 18** | 1,148.6 | **3.416** |
  | strict (S live to plan return) | 1,238.8 | 75/117 | W 99, C5 18 | 1,249.4 | **3.606** |
  | with QT, recompute | 868.6 | 104/117 | W | 882.2 | – |

  - Touched basis: 996.1 (94/117) and 1,099.7 (93/117).
  - The f = 1 ceiling, every block fitting with all four structures credited in full, is 325.0 MB → 3.346. The
    floor proves that unreachable: 24/117 blocks miss in the recompute regime and 42/117 in the strict one.
- **New invariant: at wiring the queue and the links are co-live** (the queue is the links' only source). That
  makes the W stage the binding stage on 99/117 TRAIN and 59/60 DEV blocks.
  - After the best stack, queue + edges + Buffer tape + dictionary are **97.3%** of the worker set: 1,118.1 of
    1,148.6 KiB. Bands and spill are the remaining 30.6.
  - The 24 TRAIN blocks that still miss are the high-m ords 22–25, 29–33, 82–95 and 3:

    | | m | queue | edges | tape | WS |
    |---|---:|---:|---:|---:|---:|
    | non-fitting means | 172,374 | 469 KiB | 673 | 385 | 1,621 |
    | fitting means | 95,754 | 308 | 397 | 236 | 1,027 |

  - Nothing but a smaller queue (wiring-variants reopen: a ThinQ under ~128 KB), smaller links (a decode change, the
    QC-B family) or moving the queue or tape out of the worker set (QueueTape) fits them.
- **Distinct DEV**:
  - The floor is 1,899.1 KiB (recompute) and 2,076.0 (strict), so 0/60 fit.
  - The best stack is 1,900.1. Mean frozen credit fraction f: 0.184 (hazard-free), 0.346 (with O4), 0.751
    (with O4 + QT; 2/60 fit) (`out/distinct-f.txt`).
  - Means after the best stack: queue 537, edges 793, tape 444 KiB.

### 3.5 QueueTape's counter-cost, quantified (replay, 10w; `out/model-bb.txt`, `out/groups-x1-10w.tsv`)

Per Open block, x1 TRAIN, lines (write misses; ×128 / 900,000 B = B/B). The stacks are without O5, from
`out/groups-x1-10w.tsv`. The increment column counts all groups, reads at 64 B:

| stack | capacity | queue.front without → with QT | tape.chase without → with QT | QT increment B/B |
|---|---|---|---|---:|
| S1 (hazard-free) | FA 1,536 | 3,606 → 3,606 | 3,885 → 1,306 | −0.373 |
| S1 | FA 2,048 | 3,235 → 3,606 | 3,885 → 1,306 | −0.396 |
| S1 | SA 2,048 | 2,744 → 3,606 | 3,885 → 1,311 | −0.263 |
| S1 | FA 16,384 (fits) | 114 → 3,606 | 3,885 → 1,306 | **+0.132** |
| S2 (with O4) | FA 1,536 | 3,606 → 3,606 | 3,885 → 1,306 | −0.373 |
| S2 | FA 2,048 | 2,366 → 3,606 | 3,885 → 1,306 | −0.220 |
| S2 | SA 2,048 | 2,602 → 3,606 | 3,885 → 1,311 | −0.227 |
| S2 | FA 16,384 (fits) | 104 → 3,606 | 3,885 → 1,306 | **+0.134** |

- **The increment's sign flips between 2.6 and 3 MiB of effective capacity.** On x1 the increment over A2 runs from
  −0.37 at 1.5 MiB through −0.05 at 2.5 MiB to +0.12 at 4 MiB.
- **Mechanism.**
  - Under QT the queue's 3,606 lines become Buffer-lived. At 10w the Buffers rotate (about 43), so those lines miss
    on every block.
  - The tape's first 2,579 lines then hit, because the queue pulled them in.
  - While the worker set misses the share, the queue misses anyway and QT is a pure win.
  - Once the worker set fits, the queue would have hit and QT costs **+923 lines (+0.131 B/B)**.
- **Forfeited future credit.** The queue's share of the front cliff is 0.773 × 192.02 = 148.4 MB x4 (0.354 B/B).
  Under QT, no later residency body can claim it.
- **On distinct DEV**, QT's increment is −0.69 to −0.79 B/B at 1.5–3 MiB and +0.14 to +0.18 at fit. Distinct never
  fits under any layout here, so QT is a win there.
- **Under the frozen rule** QT's counter-cost is zero: no worker-lived stack is credited the queue's lines. The frozen
  QT increment over the hazard-free stack is 3.609 → 3.354 (−0.255). In the replay at the A2-calibrated 1.5 MiB it is
  −0.373, or −0.339 with O5 in both stacks.

### 3.6 Replay cross-check of the frozen credits (not counted)

Replay B/B change against 0.5.38 (`out/model-bb.txt`; the stacks there include O5):

| stack | 1w FA 1,536 | 10w FA 1,536 | 10w FA 2,048 | 10w SA 2,048 | frozen |
|---|---:|---:|---:|---:|---:|
| A2 | −0.159 | −0.048 | −0.057 | −0.061 | −0.164 |
| +O1 | −0.493 | −0.324 | −0.459 | −0.347 | −0.358 |
| +O1 O2 O3 | −0.711 | −0.495 | −0.753 | −0.527 | −0.512 |
| +O5 | −0.755 | −0.529 | −0.833 | −0.574 | – |
| +O4 | −1.182 | −0.850 | −1.371 | −0.878 | −0.705 |
| +QT, no O4 | −1.345 | −0.868 | −1.148 | −0.793 | −0.767 |
| +QT, with O4 | −1.757 | −1.189 | −1.515 | −1.074 | −0.974 |

- At the calibrated 10w capacity the replay agrees with the frozen credits for the hazard-free stack (−0.495 against
  −0.512).
- The replay's larger 1w savings come from secondary hits (other structures start to hit). The frozen rule does not
  credit those, and the "cache model failed out of sample" closure forbids counting them.

## 4. Forecast (FROZEN 2026-12-26, before any HELD read; HELD was never read)

Conventions:
- x1 ms at 10t_direct prices; the i9 at 4.85 GHz.
- **Traffic decisions use the frozen s4 rule only** (alloc basis, FA/SA-mean attribution; the bracket is the
  attribution range).
- CPU value of credited lines: MB x4 × 0.002416 ms x1.
- Every body is priced as an increment over A2. A2 is MODEL s5's own sub-bar element (−2.15% Ir) and is not re-priced.
- net = removed − constructor − consumer delta; positive is a saving.
- Wall caps: 102.0 × B / 4.121.
- The fault–traffic coupling is UNKNOWN-transfer, micro only, never counted. W1's scale is (65–158) cycles ×
  ΔGB/s × 218,452 faults x1, with ΔGB/s ≈ 7.0 × ΔB/B.

### 4.1 Body O1, FlatEdges (verdict **sub-bar**, element)

1. **Signature.**
   - The FlatSlice word tape moves from `s.rle[used·2048..]` into `edges` at byte fs = al((17ns+12)·4 + 4096·[5ns < 1024]).
   - FlatSlice's slice length is the shipped `min(s.rle.len() − used·2048, 512 KiB + 32)`, computed by arithmetic
     from the unchanged `s.rle` length, so `limit` is bit-identical.
   - Replaces: the FlatSlice's own lines. No stage is deleted.
2. **Constructor.** One al(), one max() and one slice split a block: 0 ms.
3. **Consumer.**
   - FlatSlice `put`/`get` and the seal run the same instructions with a new base: 0 µops.
   - `edges` must hold fs + limit + 32 bytes (virtual: mean 725 KiB, at most ~2.0 MB for ns ≤ 21,844).
     **Growth must be a fresh demand-zero allocation (`vec![0u32; n]`), not `resize(.., 0)`.** The old contents are
     dead at block start. A resize would touch up to 512 KiB a worker: L83's +510 KiB RSS failure.
   - Touched growth is +14.9 KiB mean on 43/117 blocks. RSS high-water +≤ 151 KiB a worker; first-touch ≤ 38 faults
     a worker a call.
   - Delta **0 [−0.05, +0.1] ms x1**.
4. **Removed.** 81.6 MB x4 credited (f 0.728) → 0.197 ms. **Net +0.20 [+0.10, +0.25] ms x1.**
5. **Traffic.** WS 1,312.8 KiB alloc (41/117 fit), 1,173.7 touched (89/117). Removed 119.9 KiB a block.
   **−0.194 B/B over A2** (3.763).
6. **Exactness and malformed input.**
   - The FlatSlice's bytes, limit, `< 4096` refusal and `failed` overflow are identical, so the route mix is
     identical.
   - Its region is dead before C3: the arena never exceeds 17ns + 12 words and the long table sits below fs. It is
     dead after C5: wiring's links overwrite it, and no reader follows (edited_length and the chase read
     `edges[..m]` and the dictionary; R1 re-plans from symbols).
   - No new refusal.
   - B5 only if the FlatSlice accessors use unchecked indexing (the base and limit change). The fused seal-wire
     feature must compile O1 out.
7. **Closure rows.** Ledger variants (not a chunk shrink) and wiring variants (the queue is unchanged). It escapes by
   a disjoint-lifetime placement, an operation no prior row covers.
8. **Witness.** `python3 -B ledger.py` (row `A2+O1 flat`), `python3 -B extras.py growth`.

### 4.2 Body S1 = O1 + O2 + O3, best hazard-free worker-lived stack (verdict **sub-bar**; traffic 3.609)

1. **Signature.** O1, plus:
   - O2: the front writes strips straight into `edges[0..3ns)`, with `strip_end` capped at 3·21,844 words. `r.strips`
     and the C1 copy are gone.
   - O3: lit/one live as u64 at `edges` byte 262,144.
   - Replaces: the C1 strips copy, the strips Vec and the lit/one Vecs.
2. **Constructor.** 0.
3. **Consumer.**
   - The C1 copy is deleted: 12·ns B = 37.6 KiB a block at L2 bandwidth (~1,200 cycles) × 233 = −0.06 ms. Its source
     misses are the strips cliff, credited in item 4.
   - `strip_end` is the existing compare.
   - O3 changes only the bitmap base: 0 µops.
   - Delta **−0.06 [−0.15, 0] ms x1**.
4. **Removed.** 146.3 MB x4 (flat 97.1 at f 0.867, strips 31.3, lit/one 17.8) → 0.353 ms; the attribution range is
   134.8–157.5 MB → 0.326–0.381 ms. **Net +0.41 [+0.33, +0.53] ms x1.**
5. **Traffic.** WS 1,249.4 KiB alloc (73/117), 1,110.4 touched (93/117). **3.609 B/B [3.582, 3.636]**: −0.348 over
   A2, −0.512 over 0.5.38. The traffic cap moves to 89.3 ms wall. Distinct: 0/60 fit, f 0.184.
6. **Exactness and malformed input.**
   - O2 writes the bytes the C1 copy wrote, at the same addresses. `rank_nodes_from_edges` and the arena build read
     `edges[..5ns]` as before.
   - At ns > 21,844 the early `strip!` refusal (`ranks.rs:433`) replaces the later `wide(ns)` refusal
     (`open.rs:752`). Both return None to the same R1 `front_compact`, so the output and the route are identical.
     The cap never fires on TRAIN or DEV.
   - lit/one have no reader after F, on any path.
   - **B5.**
     - The front's strip stores (`*sout = …`, raw pointer) get a new base and end under the same `strip_end` guard:
       changed unsafe.
     - O3 needs an 8-byte-aligned u64 view of `edges`. That means a `Vec<u64>` backing store viewed as `[u32]` (a
       safe narrowing cast needs a dependency the crate does not have; `Cargo.toml` has no bytemuck or zerocopy), or
       a reviewed `from_raw_parts_mut` cast. This is the L45 obstruction, and it needs a B5 review either way.
7. **Closure rows.** C_nostrip (ledger) removed the strips *differently*: it was rejected, and O2 keeps strips but
   drops the copy. L45 is the typed-view obstruction, met with an aligned backing store. Wiring variants:
   untouched.
8. **Witness.** `python3 -B ledger.py` (row `A2+O1+O2+O3`).

### 4.3 Body S2 = S1 + O4, symbols in dead edges with recompute fallback (verdict **sub-bar**; traffic 3.416, above the cap)

1. **Signature.**
   - The Huffman decoder writes the block's symbols into `edges` bytes [262,144, 262,144 + S), and lit/one go after
     them.
   - `edges` keeps ≥ 262,144 + 900,100 + 2·al64(lb_max) bytes virtual (demand-zero) before H.
   - On a refusal at or after C2, the R1 path re-decodes the block's Huffman stream from the block's start bit before
     calling `front_compact`.
   - Replaces: the SymBuf's per-block lines.
2. **Constructor.** 0 placement.
3. **Consumer.**
   - S1's −0.06.
   - **Recompute on late refusals:** Wikidata ≈ 4/932 blocks (the ledger) ≈ 1 block x1 × (Huffman decode ≈ 0.163 ms
     + table rebuild) = +0.16 ms. The hi end allows 4× the refusals.
   - Delta **+0.10 [−0.15, +0.7] ms x1**.
4. **Removed.** 227.1 MB x4 → 0.549 ms; the attribution range is 209.9–244.7 MB → 0.507–0.591 ms.
   **Net +0.45 [−0.19, +0.74] ms x1.**
5. **Traffic.**
   - WS 1,148.6 KiB alloc (93/117), 1,009.6 touched (94/117). **3.416 B/B [3.374, 3.457]**, touched basis 3.400.
     The traffic cap is 84.5 ms wall, still above the 83.88 destination.
   - Distinct: 0/60 fit, f 0.346.
   - Equal to the §3.4 floor value, so no further worker-lived overlay helps.
6. **Exactness and malformed input.**
   - The symbols are read exactly as before by bitmaps and front.
   - Every refusal path is mapped. Refusals before C2 leave the symbols intact. After C2 the re-decode is
     deterministic over immutable input already decoded once without error, so it reproduces the same S symbols.
   - A re-decode mismatch is impossible. It is still handled as an internal error that falls back to the stream
     decoder (the public path), not as a panic.
   - Malformed input: unchanged, since Huffman errors arise in H before any overlay matters.
   - **B5:** the u8 view of `edges` (as in O3), and the SymBuf sink becoming a borrowed slice (changed unsafe if the
     decoder writes through raw pointers).
   - Unknown: the late-refusal rate off Wikidata (count it per corpus first).
7. **Closure rows.** Fallback liveness (pic-DECISION wiring row; lessons R1). It escapes by *recompute* rather than
   by moving the refusal earlier, and the recompute is charged.
8. **Witness.** `python3 -B ledger.py` (row `A2+O1+O2+O3+O4`), `python3 -B floor_credit.py`.

### 4.4 Body S3 = S1 + QueueTape, the composition that crosses the cap (verdict **sub-bar on CPU**; traffic 3.354, below 3.39)

1. **Signature.** S1, plus W1 C: the front's queue destination is the Program tape (calloc-zeroed, never truncated,
   recycled with the Program). The chase lays pages downward from max(al512(used·2048), pages·512). Under O1 the
   FlatSlice is in `edges`, so the ranks route no longer uses `s.rle`.
2. **Constructor.** 0.
3. **Consumer.** S1's −0.06, plus QT's fault delta 0 [−0.6, +0.4] (W1 §3.3). Delta **−0.06 [−0.75, +0.4] ms x1**.
4. **Removed.** 253.1 MB x4 → 0.611 ms; the attribution range is 240.5–265.7 MB → 0.581–0.642 ms.
   **Net +0.67 [+0.18, +1.39] ms x1.**
5. **Traffic.**
   - WS 983.0 KiB alloc (100/117), 885.0 touched (104/117). **3.354 B/B [3.324, 3.384]**, touched basis 3.347:
     below 3.39 under every attribution. **The traffic cap moves to 83.0 ms wall.**
   - Distinct: 0/60 fit, f 0.591.
   - Counter-cost (§3.5): +0.13 B/B once the worker set would fit, and the queue's 148.4 MB is forfeited. It
     composes against any later body that cuts the worker set below the share.
6. **Exactness and malformed input.**
   - S1's, plus W1 C §3.3 item 6. The queue's sole reader finishes before the chase's first page write.
     `in_out = len/2048` is unchanged, so the front's `chunks == in_out → None` fires on the same blocks.
     `max_pages·512 > n` is still refused. Fallback after any refusal is `front_compact` from symbols, which never
     reads the queue.
   - **B5:** the front's 32 B queue stores get a new base pointer under the same slice-length guard, plus S1's items.
7. **Closure rows.** Ledger variants (A2, B1–B3), wiring variants (queue size unchanged) and output residency (not
   touched; the owner levers are in §5).
8. **Witness.** `python3 -B ledger.py` (row `A2+O1+O2+O3+QT`), `python3 -B extras.py bb` (the QT increment).

### 4.5 Body S4 = S2 + QueueTape (verdict **sub-bar on CPU**; traffic 3.147)

- Removed 340.1 MB → 0.822 ms (attribution range 0.776–0.868). Consumer S2's +0.10 [−0.15, +0.7] plus QT's 0
  [−0.6, +0.4]. **Net +0.72 [−0.32, +1.62] ms x1.**
- WS 882.2 KiB (104/117), 784.2 touched (107/117). **3.147 B/B [3.101, 3.192]**; traffic cap 77.9 ms wall.
- Obligations are S2's plus S3's.

### 4.6 Body O5, LUT in dead edges (verdict **sub-bar**; sensitivity only)

- The 22 KiB written LUT part goes to `edges[0..22 KiB)` at H; the front's strips overwrite it at F.
- 0 µops (a new base for the table fill), plus the re-decode's table rebuild under O4.
- Credit is fill_lut × f ≈ 18.8–20.7 MB → 0.05 ms, **−0.047 B/B**. It is not frozen-admissible: the LUT is outside
  the MODEL s4 WS list.
- With O4 it reaches 3.369 [3.327, 3.411] (§3.3).
- B5: the decoder's table writes into a borrowed `edges` view.

### 4.7 Body "FlatSlice into the dead SymBuf" (task candidate; verdict **stop**)

- It removes at most min(flat, syms) ≈ 103.7 KiB, and needs the SymBuf to grow by 31 KiB on the mean block.
- It carries the fallback-liveness hazard, because the symbols are live to plan return.
- Bound: its credit is at most O1's 81.6 MB × (103.7 / 119.9) ≈ 70 MB (0.17 ms). Its recompute charge is S2's +0.16
  [0, +0.7]. **Net ≈ 0.0 [−0.5, +0.17] ms x1** (estimate, as a bound).
- O1 removes the whole FlatSlice (119.9 KiB net of edges growth) with no hazard, so O1 dominates it. Killed.

### 4.8 Family "worker-lived-only overlay stack to ≤ 3.39 B/B" (verdict **stop**)

- The floor of §3.4 bounds every worker-lived layout: frozen B/B ≥ **3.416** with the O4 recompute and ≥ **3.606**
  with the symbols kept live. That is 0.026 and 0.216 B/B above the cap.
- The remaining excess on 24/117 blocks is queue + links + Buffer tape at wiring. Only a queue or links change (a
  decode change) or a Buffer-lived placement (QueueTape) moves it.
- **Layout alone, worker-lived, cannot lift the cap without a decode, Buffer or output change.**

## 5. Owner levers (noted, not counted)

- **NT stores or eviction hints for the fresh output.** The output is 14,062 lines (878.9 KiB) a block, the largest
  competitor for the share. This is the MODEL s6 output-residency row, reopen "i9 oracle H2".
- **Worker-affine Buffers (finish-local scheduling).** These would make the tape and dictionary worker-lived. That
  removes QueueTape's counter-cost, and the 10w finish read of ~0.31 MiB of another worker's Buffer.
- **Larger effective share** (fewer workers or SMT placement). In the replay, QT's increment turns positive above
  ~2.6–3 MiB.

## 6. Counterevidence and risks

- **The frozen rule ignores secondary hits.** The replay credits 1.4–1.7× more than the frozen rule at 1w and 1.5 MiB
  (§3.6). If that upside is real, the hazard-free stack alone could reach about 3.41 (1w) to 3.63 (10w). It is not
  counted, per the cache-model closure.
- **The frozen WS excludes the LUT** and the 10w finish footprint. Counting the LUT without claiming O5 moves S2 by
  +0.002 B/B (3.416 → 3.418).
- **The attribution splits are replay shares.** Front to strips 0.190 [0.121, 0.259]; memcpy to symbols 0.652
  [0.603, 0.701]. Under the FA split, S2 would cross the cap (3.374). The central and SA splits do not.
- **The QueueTape sign flip is a replay result** (E1-modelled). The analytic line count agrees: +923 lines
  (+0.131 B/B) against the replay's +0.132–0.135.
- **A2's own price** (s5, −2.15% Ir) is not re-checked here.
- **The 0.5.38 traffic is an E3 measurement from 0.5.35** (4.121). Every B/B here is a model forecast, never a
  measurement.

## 7. Next questions

1. Native A/B of S3 (A2 + O1 + O2 + O3 + QT) at ten workers on the i9: uncore or IMC B/B and DLmw by structure,
   including the finish footprint. This is the first composition that forecasts ≤ 3.39 B/B under the frozen rule.
   It needs B5 for the strip, queue and bitmap-view changes and malformed-input equality (error kind, block and bit)
   with the shipped decoder.
2. Count refusals at or after C2 per corpus (`try_program_ranks` exits). That prices O4's recompute off Wikidata
   before O4 joins any stack.
3. The 24 non-fitting high-m TRAIN blocks and all of distinct are bound by the wiring-stage co-liveness of queue and
   links. Is there a ThinQ under ~128 KB (the wiring-variants reopen), or a 3-byte link form at ≤ 1.1 B a retained
   row, whose decode costs less than the residency it buys?
4. Can the Buffer become worker-affine (an owner lever)? If so, QueueTape's counter-cost vanishes, and the tape and
   dictionary join the overlay inventory.
5. An i9 check of the replay's secondary-hit upside (§3.6). If real, the frozen s4 rule under-credits worker-set
   cuts by ~1.4×.

## 8. Witness commands (all from `waves/W2/overlay-traffic-stack/`)

```
python3 -B params.py x1 > out/params-x1-train.tsv
python3 -B params.py distinct > out/params-distinct-dev.tsv
python3 -B params.py validate 0 37 90
(cd lru && CARGO_TARGET_DIR=$PWD/target cargo build --release)
python3 -B calib.py > out/calib.txt
python3 -B ledger.py > out/ledger.txt                  # also out/ledger-blocks-{x1,distinct}.tsv
python3 -B floor.py > out/floor.txt
python3 -B floor_credit.py > out/floor-credit.txt
python3 -B residue.py > out/residue.txt
python3 -B extras.py growth > out/edges-growth.txt
python3 -B extras.py fdist > out/distinct-f.txt
python3 -B curves.py x1 > out/curves-x1.tsv            # ~4 min each
python3 -B curves.py distinct > out/curves-distinct.tsv
python3 -B extras.py bb > out/model-bb.txt
python3 -B groups.py x1 10w > out/groups-x1-10w.tsv
python3 -B groups.py x1 1w > out/groups-x1-1w.tsv
python3 -B groups.py distinct 10w > out/groups-distinct-10w.tsv
python3 -B stacks.py x1 > out/stacks-x1.tsv
```

Inputs:
- the captures (`UC_DATA`, `tools/blocks.py`);
- `research/cost-map/results/block-costs.tsv`;
- `waves/W1/compressed-permutations-residency/out/qc_train.tsv`;
- `waves/W1/short-context-blocks/out/replay-distinct-dev.jsonl`;
- `model/inputs/twm-LEDGER.md`.

The Rust target directory under `lru/target` is gitignored. No large dumps were kept.
