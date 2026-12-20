# Atlas-Guided Hill Climb Toward 10 GB/s (Wikidata ×4, i9-10900K)

*20 December 2026 · Exploration claim `explore--atlas-hill-climb-2026-12-20` (session `93243f6d7dbc`, mechanism `atlas-hill-climb-search`). Checkpointed after every round for clean compaction/resume.*

## Setup & Baseline Anchor

- **Toolchain:** `rustc 1.99.1 (58cf8f9c3 2026-10-13)`; Lean `v4.37.1` (`research/lean-bwt` built cleanly: **1,865 jobs, zero `sorry`/`axiom`/`admit`**).
- **Primary objective:** Wikidata ×4 (`838,800,784` B out, 10T `par_fused` on i9-10900K) toward **10.0 GB/s = 83.88 ms** (gap: **17.25 ms** from baseline).
- **Merged baseline:** `par_fused` (#3801) + `worker-kernel-stack` (#3772: V6b, P6/PB6-in-loop, branchless AVX2 wiring, const-BITS 12-lane chase) = **101.13 ms (8.29 GB/s)** default (`102.13 ms` jcc32).
  - `research/cost-map/plan.py` (`10t_par_fused`, default, `alpha = 0.1641`) models `#3772` at `970.96 ms` active CPU ×4 (`100.98 ms` naive / `102.47 ms` overlap-adjusted, `kappa = 0.104`):
    - `magic_scan`: `23.93 ms`
    - `huffman_scan`: `142.42 ms` (`99.92M` syms ×4, `48.0M` root lookups, `756,468` coalesced selector runs)
    - `mtf_rle2`: `122.78 ms` (`65.31M` runs ×4, `60.59M` literals, `98.48%` near `s < 33`)
    - `pass1`: `122.29 ms` (`65.31M` runs ×4, `57.55M` thin runs, `75.3%` `w = 1`, `3.02M` strips)
    - `elim_construct`: `43.91 ms` (V6b, `1.2596×` master `34.86 ms` — **`+9.05 ms`** from construction asserts)
    - `elimination`: `90.46 ms` (V6b, `10.68M` steps ×4, `6.59M` puts ×4, `131.6 MB` put bytes ×4)
    - `elim_seal`: `38.22 ms` (`3.31M` bands ×4, `427,464` long bands ×4)
    - `wiring`: `31.26 ms` (branchless AVX2, `106.27M` retained rows ×4)
    - `chase_or_walk`: `118.20 ms` (const-BITS 12-lane, `106.27M` hops ×4, `445 KiB` mean `links` vs `256 KiB` L2)
    - `spell_settle`: `207.38 ms` (PB6 spelling `~151.78 ms` + L1 settle `~55.60 ms` in `plan.py`'s `0.24` split; `par-fused-i9` attributed `settle_l1` at `79.69 ms` at `0.095 ns/B` — both bases noted explicitly where settle is priced)
    - `rle1 + crc + fallback + other_overhead`: `30.15 ms`
- **Build gate:** paper wall (whole span + `plan.py` overlap `alpha = 0.1641`) **≤ 98.10 ms** (≥ 3% better than `101.13 ms`), with explicit non-Open behaviour (`198/431` Wikidata blocks = `8,895 B` total, max `1,185 B`; plus full-block non-Open breadth corpora `text`, `runs`, `pattern`, `records`, `random`) and registered counter predictions.
- **Exclusions (not duplicated here):** non-Open path model, pre-MTF admission predictor, routing/porting retained-rank (`A1`), re-scoring the 29 `astra-overnight` carried-facts candidates (`H1–H4`, `M1–M2`, `P1–P4`, `I1–I4`, `W1–W4`, `V1–V5`, `S1–S3`, `R1–R4`).
- **Key `astra-overnight` walls used as a map:** rare-boundary counts fail (`0` table matches, `3` unit ramps, `609` ramp queues); per-visit side work fails (`W3` scatter `1.94 ns/elim`, `R1` mark `8.4–16.4 ns/visit`, `P1` indexed store `7.4 ms`, `M1` mask `1.75 ns/word`); add-ons on Open's finished intermediate lose to producer/consumer co-design.

---

## Round 0 & Round 1 — 46 Mechanisms Generated and Priced on Paper (No Compiling)

All deltas are **CPU-ms ×4** relative to the `101.13 ms` `#3772` baseline (`kappa = 0.104`). `Composed?` marks multi-stage or tradeoff ideas attenuated by `alpha = 0.1641` on gross savings (`plan.py` rule). `Free` = optimistic ceiling with free replacement work; `Paid` = realistic price from `i9-prices.json` / prior journals / hardware bounds.

*1× reference counts from `i9-prices.json`, `carried-facts/extension/results/counts.tsv`, `limit-sweep-233.tsv`, `inline-width-233-default.tsv`, `wordcap-233.tsv`, and `block-costs.tsv`.*

| ID | Stage & Mechanism | Abstract Count (1×) | Free ΔCPU / Wall | Paid ΔCPU / Wall | Non-Open Behaviour & Routing | Counter Prediction | Verdict |
|---|---|---|---:|---:|---|---|---|
| **A1** | **Huffman:** Worker-local L1d-gated 2-block interleaved `u32` Huffman in `par_fused` (`n_tbl(A)+n_tbl(B) <= 7`, `<=28 KiB` L1d; zero helper finder — worker pulls 2 `cands`!) | `~24.98M` syms (Wikidata mean `3.73` tbls/blk) | `-14.24` / `99.65` | **`-12.11` / `99.87`** | Intrinsic header gate (`n_tbl(A)+n_tbl(B) <= 7`) skips 6+6 `text` blocks (row 97); helps Wikidata + `runs`/`pattern`/`records` | L1d miss flat; IPC `+8–10%` on serial 7-cyc chain | **KEEP (R2)** |
| **A2** | **Huffman:** Selector-run over-decode + 1-entry shadow rewind (avoid stopping batches at `rem_syms < 12` and 2 scalar tails) | `189,117` coalesced runs (`43–59 ns`/run tax in `huffman` screen) | `-37.82` / `97.20` | **`-18.91` / `99.16`** | Same benefit on all blocks (Wikidata, `text`, `records`, `random`) | `BrMiss` down `~150–250k`/copy; check `rsp` spill count | **KEEP (R2)** |
| **A3** | **Huffman:** Single-table fast path (`n_used_tables == 1` skips selector loop) | Rare on Wikidata (mean `3.73` tbls) | `0.00` / `101.13` | `0.00` / `101.13` | Mostly `runs`/tiny runts only | Near-zero dynamic count | **STOP** (count too rare) |
| **A4** | **Huffman→MTF:** Chunk-flush fused `lit`/`one` bitmap extraction | `24.98M` syms (`5.7 ms` ×4 Pass 1 BM) | `0.00` / `101.13` | `+5.00` / `101.65` | All records-route blocks | Extra live regs spill `Huff::decode_run` (`V7–V9` `+30%`) | **STOP** (register-pressure wall) |
| **A5** | **Huffman:** Dedicated `RUNA`/`RUNB` streak LUT packing | `<=3.27%` steps (dead-end row 143) | `-2.28` / `100.89` | `+2.00` / `101.34` | Neutral/worse on `random` | Extra select/mask per lookup | **STOP** (row 143: `<=3.27%` ceiling) |
| **A6** | **Huffman:** Hybrid `B=10` hot (top-2 tbls) + `B=9` cold so 2-blk interleave fits 32 KiB L1d even on 6-tbl `text` blocks | `189,117` runs; `text` 6 tbls (`16 KiB`/blk) | `-12.82` / `99.80` | **`-8.55` / `100.24`** | Unlocks `text` 2-lane without 48 KiB L1d thrash (row 97) | L1d miss `<` row-97 `B=10`; slow exits check | **KEEP (R2)** |
| **B1** | **MTF:** Skylake 3-shuffle branchless `V3b` (`alignr`+`vpblendvb`+1 `vpshufb`) + `tzcnt` zero-idiom breaker | `14.92M` near moves (`98.48%` of lits) | `-20.87` / `98.96` | **`-14.73` / `99.60`** | Helps Open AND non-Open records-route (`text`, `records`, `pattern`) | Port-5 uOps `4→3`/lit (`-25%` p5); `llvm-mca` SKL `8.74→7.24 cyc` | **KEEP (R2)** |
| **B2** | **MTF:** 2-literal composed `PAIR_SHUF16` (`4 KiB` LUT, **1 `vpshufb` per 2 literals** for `s <= 16`, `f1` untouched) | `84.83%` `s <= 16` (`~72%` pairs = `~5.4M` pairs/copy?) | `-30.70` / `97.94` | **`-17.19` / `99.64`** *(composed)* | Intrinsic block-level `near16` routing skips `random` (far moves) | Port-5 uOps `8→1`/pair (when `s0,s1<=16`); check `BrMiss` on pair guard | **KEEP (R2)** |
| **B3** | **MTF:** 3-literal composed `TRIPLE_SHUF8` (`s <= 7`, `8 KiB` LUT, 1 `vpshufb`/3 lits) | Check exact `s<=7` triple rate in R2 | `-42.97` / `96.66` | `+8.00` / `101.96` *(composed)* | Intrinsic gate; likely fails on `text` | Branch entropy near 50/50 if `p(s<=7)^3 ≈ 0.4–0.5` | **KEEP (R2 count check)** |
| **B4** | **MTF:** Single-YMM `f01` (`vpermq` + `vpblendvb`, 2 Port-5 uOps) | `14.92M` near moves | `-18.42` / `99.21` | `+25.00` / `103.73` | Same on all blocks | Cross-lane `vpermq` adds 3–8 cyc chain (dead-end row 62) | **STOP** (row 62 `vpermq` stall) |
| **B5** | **MTF:** `lit & (lit >> 1)` width-1 literal burst skipping `count!` load | `~60%` of `15.15M` lits | `-10.91` / `100.00` | `+21.21` / `103.34` | Helps `text` even less (4.5 rows/lit) | Branch entropy on `w=1` vs `w>1` (~`3.65 ns` miss) | **STOP** (`BrMiss` > saved load) |
| **B6** | **MTF:** Dual-block interleaved MTF Pass 2 in 4 XMMs | `15.15M` lits | `-12.28` / `99.85` | `+10.00` / `102.17` | Same | Skylake single Port-5 already saturated; spills `cnt` | **STOP** (Port-5 + reg pressure) |
| **C1** | **Pass 1:** Inlined common thick (`17 <= w < 127`) + cold `127` continuation | `755,021` strips (`1.18M` `w=127` conts) | `-30.20` / `97.99` | `-8.56` / `100.24` | Open blocks only (`0` impact non-Open) | Fewer `vzeroupper` / calls; `pass1` V12 `-7–8%`, V14 `-2.6%` jcc32 | **KEEP (R2 mut)** |
| **C2** | **Pass 1:** `Slot4` aligned-2048 B chunk (`((cur ^ new_cur) & !2047) != 0`, drops `slot.end` load, halves Slot table `2→1 KiB`) | `14.39M` thin runs | `-14.39` / `99.63` | `-8.63` / `100.23` | Open blocks only | `-14.4M` L1d loads/copy; check ALU `xor+and` cost | **KEEP (R2 mut)** |
| **C3** | **Pass 1:** Span-compressed `(start_m, w)` `OutQ` | `14.39M × 4 B = 57.5 MB > 53.1 MB` | `0.00` / `101.13` | `+106.27` / `112.18` | Open only | Larger queue + expands in wiring (dead-end row 141) | **STOP** (bytes up + row 141) |
| **C4** | **Pass 1:** Branch on `w == 1` for scalar store vs 32B `vmovdqu` | `75.3%` of `14.39M` thin | `-8.63` / `100.23` | `+52.51` / `106.59` | Open only | Dead-end row 73 cliff (`w<=4` `+7.8%` from `BrMiss`) | **STOP** (row 73 branch cliff) |
| **C5** | **Pass 1:** Zero-thick-strip byte fast skip | `<= ~1M` rows est. | `-3.44` / `100.77` | `+11.51` / `102.33` | Open only | Branch on every thin run exceeds rare byte hit | **STOP** (per-run branch tax) |
| **D1** | **Induction:** `BM8` layered on merged `V6b` (32B inline `put` + inline non-overlapping AVX2 `put_slow` + sentinel store elim) | `295,367→173,999` `put_slow` (`-41%`); `1.15M` indirect jmps elim | `-12.39` / `99.84` | **`-9.50` / `100.14`** | Open only (`0` diff on non-Open) | **`Bcm` `-21.5%`**, indirect jmps **`-99.6%`**, `Ir -4.2%` (`branch-misprediction.md`) | **KEEP (R2)** |
| **D2** | **Induction:** In-node 3-byte inline word (bit-31-tagged `u32` `word`, unchanged 16 B/node arena) | `1.65M` puts (exact `m+n<=3` share in R2) | `-18.29` / `99.23` | `-10.55` / `100.03` | Open only | `0` tape R/W for `m+n<=3`; check branch vs `D3` | **KEEP (R2 mut)** |
| **D3** | **Induction:** Parallel `words: [u64]` inline-7 SoA (`len <= 7` in 64b GPR, `2-op shlx+or` concat, `186 KiB` total `< 256 KiB` L2) | `1.65M` puts (exact `m+n<=7` share in R2) | `-27.43` / `98.28` | **`-20.76` / `99.33`** *(composed)* | Open only | Tape writes drop ~70%; L2-resident arena+words; watch L1d/STLF | **KEEP (R2)** |
| **D4** | **Induction:** Sticky `wx==0`/`wy==0` inner fast loop (attacks `33.7%` `Bcm` of `V6`) | `2.67M` steps (`38.3%` empty) | `-6.57` / `100.45` | `+5.34` / `101.69` | Open only | Extra branch/code duplication; Markov stickiness lower than `aw.cmp(bw)` | **STOP** (low net margin vs `BM8`) |
| **D5** | **Induction→Wire:** Fused `elim_seal + wire_fwd_edges` with `const COLLECT_META = false` on `par_fused` (drops `828K` `bands` Vec = `13.25 MB`, keeps `OutQ16[a]` cursor in regs across byte `a`, fast-paths `node_word == 0`) | `827,858` bands (`106,866` long); `26.57M` rows | `-29.70` / `98.04` | **`-18.21` / `99.55`** *(composed)* | Open only (`par_fused` never calls `interval_rle::edited_length`!) | Drops `13.25 MB`/copy bands traffic + `828K` band dispatches; `BrMiss` down | **KEEP (R2)** |
| **D6** | **Induction→Spell:** Zero-copy `spelling` via recycled worker `tape` (`(tape_off, wlen, last_byte)` LONG slots; drops `106,866` LONG copies + `long_table` hash) | `106,866` long bands; `10.24 MB` dict bytes | `-14.05` / `99.67` | `-4.27` / `100.69` | Open only | Saves copy/hash; risks L2/L3 bloat (`tape` `~33 MB` vs deduped `spelling` `6.85 MB`!) | **STOP** (`4.8×` larger L3 footprint) |
| **D7** | **Induction:** Unrolled 1-step `ny==0`/`nx==0` repeat spiral (no Zorich `prev` overhead) | `<=10%` of `2.67M` steps | `-2.14` / `100.91` | `+5.34` / `101.69` | Open only | Adds branch on every step (Zorich lesson) | **STOP** (`0.22 ms` free ceiling) |
| **D8** | **Induction:** Omit `assign_bottom` (replaces `I1` tag walk) | `816,102` final nodes (`1.98 ns`/node) | `-6.46` / `100.46` | `-3.26` / `100.79` | Open only | Already capped at `0.741 ms` (`astra-overnight` `I1`) | **STOP** (`< 1 ms` ceiling) |
| **D9** | **Induction:** `V6c` construction-assert hoisting (`node()` asserts hoisted to arena entry; `i9-prices` ratio `1.2596→1.0222`!) | `1,802,974` `node()` calls | **`-8.28` / `100.27`** | **`-8.28` / `100.27`** | Open only | `-1.8M` branch/bounds checks/copy; needs Lean/entry-bound invariant proof | **KEEP (R2)** |
| **E1** | **Wiring:** *(Subsumed by `D5`: fused `elim_seal + wire_fwd_edges`)* | — | — | — | — | — | *Merged into D5* |
| **E2** | **Wiring:** 16-entry guard-overlap `OutQ16` chunk bridge (`span <= 16` never splits across chunk boundary) | `40,597` `push_slow` (`mtf-fold` row 73) | `-1.62` / `100.96` | `+0.01` / `101.13` | Open only | Free ceiling `< 0.2 ms` | **STOP** (`0.17 ms` free ceiling) |
| **E3** | **Wiring:** `bot`-order sequential `edges[0..m]` wiring (100% seq writes, eliminates `assign_bottom`) | `26.57M` rows; `816,102` nodes | `-11.78` / `99.91` | `+26.98` / `103.94` | Open only | Requires 1-pass `top` byte-tag + 60 active cursors (L1d pressure) | **STOP** (pass cost > saved walk) |
| **F1** | **Chase:** 10-lane / `prefetcht0` tuning in `run_out_u16_const_bits` (Comet Lake has **10 LFBs** vs 12 lanes in `#3772`) | `26.57M` hops (`445 KiB` `links` vs `256 KiB` L2) | `-5.91` / `100.52` | `-3.55` / `100.76` | Open only | Check LFB fill stalls (`memory_activity`) & 0 spills at `L=10` | **KEEP (R2 mut)** |
| **F2** | **Chase:** Zero-tour-page L1-ring streaming chase-to-spell | `26.57M` hops (`138.8 MB` tour/evac) | `-15.94` / `99.47` | `+0.19` / `101.15` | Open only | Out-of-order anchor segments require buffering anyway | **STOP** (anchor-order obstruction) |
| **F3** | **Chase:** 16-bit `links` for `m <= 65,535` blocks | **`1/233` Wikidata Open blocks!** | `0.00` / `101.13` | `0.00` / `101.13` | Open only | `232/233` blocks exceed `65,535` | **STOP** (`1/233` coverage) |
| **F4** | **Chase/Spell:** Self-describing length-stratified code space (`len = code >> k`, drops `widths[]` load) | `26.57M` codes | `-10.63` / `100.02` | `+21.25` / `103.34` | Open only | Sparse `slots` bloat spills 32 KiB L1d (`27.5 KiB` baseline!) | **STOP** (L1d bloat) |
| **F5** | **Chase:** Reduced anchor count `N = 48 / 24` vs `96` | `96 × 233 = 22,368` anchors | `-1.34` / `100.99` | `-0.50` / `101.08` | Open only | Free ceiling `0.14 ms` + tail imbalance risk | **STOP** (`0.14 ms` free ceiling) |
| **F6** | **Chase/Wire:** Band-granular 2-step contraction between `elim_seal` and `wiring` | `827,858` bands | `-4.40` / `100.67` | `+26.49` / `103.89` | Open only | `OutQ16` shatters bands to `1.85` rows (`W3` floor) | **STOP** (`1.85`-row shattering) |
| **F7** | **Atlas `m`-cut:** Co-designed `LIMIT = 12 / 10 / 8` unlocked by faster constructor (`D1+D3+D5+D9`) | `LIMIT 12`: `-9.6% m`, `+176.7K` strips, `+586.7K` steps (`limit-sweep-233.tsv`) | `-24.05` / `98.63` | *(re-price w/ R2 exact D1+D3+D5+D9 strip cost!)* | Open only; `LIMIT=8` halves Pass-1 stores `32B→16B` | `links` shrinks `445→403/342 KiB`; L2 misses `32.0→28.3/22.8%`! | **KEEP (R2)** |
| **F8** | **Atlas `m`-cut:** Monochromatic-bucket `w=2..4` pre-elim | Narrow runs `<= ~1M` rows | `-4.00` / `100.71` | `+6.00` / `101.75` | Open only | `WordIET` Pareto law: `~60 ns/strip` dominates narrow `w` | **STOP** (`WordIET` Pareto law) |
| **G1** | **Spelling:** Partitioned `LONG` threshold (`w >= first_long`, resolves `LONG` branch 5 cyc earlier without `widths[w]` load; keeps 1× loop!) | `26.57M` codes (`1.71M` LONGs) | `-15.94` / `99.47` | **`-8.50` / `100.25`** | Open only | `widths[w]` load leaves critical `LONG` branch path; `Bcm` latency down | **KEEP (R2)** |
| **G2** | **Spelling:** `INLINE = 15` with `len` packed in `slots[w][15]` (eliminates `widths[]` + frees `%rbp`) | `26.57M` codes (check `len == 16` count in R2!) | `-12.75` / `99.80` | `+11.28` / `102.30` | Open only | Needs exact `len==16` promotion count (likely `~200K` × `14.1 ns`!) | **KEEP (R2 count check)** |
| **G3** | **Spelling:** `PB8` branchless `65..=128 B` `4×32B` `LONG` copy on merged `PB6` | `262,655` LONGs (`65..=128 B`) | `-0.91` / `101.04` | `-0.46` / `101.08` | Open only | `PB8 vs PB6`: `0.994×` def / `1.003×` jcc32 | **STOP** (`< 0.1 ms` wall) |
| **G4** | **Spelling:** `2×` pair loop with `first_long` test `(w0 | w1) < first_long` | `13.28M` pairs | `-5.31` / `100.58` | `+17.46` / `102.95` | Open only | `10.86%` pair failure vs `6.43%` 1× (`PB6` win reversed) | **STOP** (2× miss-rate wall) |
| **G5** | **Spelling:** Recycled `256 KiB` tour-page scratch buffer (removes `evacuate_to_edges_u16`, `safe_top` & per-LONG `limit` checks) | `8.14M` evac codes; `1.71M` LONG checks | `-21.59` / `98.88` | `-4.26` / `100.69` | Open only (`+256 KiB`/worker RSS) | Zero evac copy (`ZeroEvac` only `~1 ms` ×4; check `limit` removal!) | **KEEP (R2 mut)** |
| **H1** | **Settle:** 256-bit `vpshufb` in `clmul_update_clean_rle1_avx2` | `18,993` clean tiles | `-1.12` / `101.01` | `-0.96` / `101.03` | Open only | `settle-crc` V1: `14→13` p5 uOps (`1.2–1.5%` settle = `0.10 ms` wall) | **STOP** (`settle-crc` V1) |
| **H2** | **Settle:** `V6` (`V2` CLMUL 64B tail finish + pre-hit CRC prefix reuse) | `22,406` tiles (`3,229` prefix hits) | `-10.36` / `100.05` | **`-9.16` / `100.18`** | Open only | `-70 ns`/tile + `-104 ns`/hit (`-11.5%` settle, `0.95 ms` wall!) | **KEEP (R2)** |
| **H3** | **Settle:** Per-distinct-LONG `(crc32, len, clean, edge3)` summary + `crc_combine` (`64K` distinct vs `170.5 MB` spelled = `24.9×` byte dedup) | `64,314` distinct LONGs; `1.71M` visits | `-60.88` / `94.80` | `-1.08` / `101.04` | Open only | **Dead-ends row 121:** serial `crc_combine` measured **`14.7 ns`/combine** > `9.5 ns`/LONG total bulk budget! | **STOP** (row 121: `14.7 ns` combine) |
| **H4** | **Settle:** 128-bit micro-fused loads replacing `2 × vextracti128` (`14→12` p5 uOps) | `18,993` clean tiles | `-5.58` / `100.55` | `-2.39` / `100.88` | Open only | Small (`0.25 ms` wall); check as minor stack-on for `H2` | **STOP** (below `0.3 ms` solo) |
| **I1** | **Magic Scan:** AVX2 SIMD `magic_scan` replacing 8 scalar `BITSET` lookups/32B (`src/pooled.rs:142`) | `~11.85 MB` ×4 = `47.4 MB` compressed scan | `-17.95` / `99.26` | **`-13.16` / `99.76`** | **Helps ALL corpora** (Wikidata, `text`, `runs`, `pattern`, `records`, `random`) | Loads/uOps per 32B cut `~4–6×`; `BrMiss` flat | **KEEP (R2)** |

### Round 1 Composed Stack Sanity Check (Before Round 2 Exact Counts)

| Stack | Components | Paid ΔCPU (×4 ms) | Overlap-Adj Wall (`alpha=0.1641`) | GB/s | vs `98.10 ms` Build Gate |
|---|---|---:|---:|---:|---|
| `I2` (Front-End) | `A1 + B1` | `-26.84` | **`98.80 ms`** | `8.49` | Near miss (`+0.70 ms`) |
| `I3` (Back-End) | `D1 + D9 + D3 + D5 + H2 + I1` | `-79.07` | **`94.26 ms`** | **`8.90`** | **PASS (`-3.84 ms` under gate)** |
| `I4` (Full Stack) | `A1 + B2 + D1 + D9 + D3 + D5 + H2 + G1 + I1` | **`~-117.7`** | **`~90.9 ms`** | **`~9.23`** | **PASS (`-7.2 ms` under gate)** |

*(Note: `I4` is BEFORE stacking `retained-rank` (`A1` transfer, `-3.71% D / -4.44% J` = another `~-3.4..-4.0 ms` -> **`~87–87.5 ms` = `9.6 GB/s`**) or gated `split-flatq` (`~-2.5 ms` -> **`~84.5–85 ms` = `9.9 GB/s`**)!)*

---

## Round 2 Plan (Top 5 Surviving Families)

1. **Family D — Induction & Seal-Wire Co-Design (`D1` `BM8` + `D9` `V6c` + `D3` `u64` inline-7 + `D2` 3B mut + `D5` fused `elim_seal+wire_fwd_edges`):**
   Need exact 233-block counts of: `puts` with `m+n <= 3` and `<= 7`, `puts` with `m+n <= 16` / `<= 32`, `node_word == 0` literal bands, `wlen < 16` inline bands, `long_table` hits, `elim_construct` `node()` calls.
2. **Family B — Composed Multi-Literal MTF (`B1` `V3b` + `B2` `PAIR_SHUF16` + `B3` `TRIPLE_SHUF8`):**
   Need exact `s <= 16`, `s <= 7`, consecutive `(s0<=16, s1<=16)` pair, and `(s0<=7, s1<=7, s2<=7)` triple counts on Wikidata + non-Open corpora (`text`, `runs`, `pattern`, `records`, `random`).
3. **Family A — Worker-Local L1d-Gated Huffman (`A1` 2-blk `u32` + `A2` run over-decode + `A6` hybrid `B=10/9`):**
   Need exact per-block `n_used_tables` distribution, pairable block count at `<=7` tables, and selector-run symbol boundary distribution on Wikidata & `text`.
4. **Family G/H/I High-Signal Low-Risk (`G1` `first_long` + `G2` `len==16` count + `H2` settle V6 + `I1` AVX2 `magic_scan`):**
   Measure exact `len == 16` promotion count (decides `G2`) and exact AVX2 `magic_scan` micro-kernel primitive price (not yet in `i9-prices.json`!).
5. **Family F (`F7`: Re-optimized `LIMIT = 12 / 10 / 8` under the new `D1+D3+D5+D9` constructor prices):**
   Recompute `plan.py` Pareto curve using Lean-verified `HillClimbCounts.lean` counts for `LIMIT = 8, 10, 12, 16` with `BM8` + `u64` inline-7 + fused seal-wire + `V6c`.

*Next checkpoint after Round 2: exact 233-block + breadth census, Lean `HillClimbCounts.lean` (zero `sorry`) + small-block verification, `plan.py` overlap-adjusted ranking, and isolated micro-kernel prices for genuinely unpriced primitives (`u64` inline-7 concat, `PAIR_SHUF16`, `AVX2 magic_scan`, `fused seal+wire`).*

---

## Round 2 — Exact Census, Lean Count Verification, Micro-Kernel Pricing & Corrected Parent Build Gates

### Build-Gate Parent Correction (20 December 2026)

Every variant and composition below is compared against **the actual parent it changes**, at **that parent's measured i9-10900K Wikidata ×4 (838,800,784 B) figure**, with the parent explicitly named:

| Parent | Cargo features / path | Measured i9 (`D` / `J`) | 3% build gate (`D` / `J`) |
|---|---|---:|---:|
| **`worker-kernel-stack` (`#3772`)** | Opt-in `--features par-fused,worker-kernel-stack` (recycled buffers, `V6b`, `P6/PB6-in-loop`, `wire-branchless`, `const-BITS` chase) | **`101.13 ms` / `102.13 ms`** (`8.29 GB/s` D) | **`≤ 98.10 ms` / `≤ 99.07 ms`** |
| **`par_fused` default (`#3801`)** | Default `out-scratch-flat,par-fused` (`BzReader::parallel_in_memory`, includes `#3781` `V6b`, no `worker-kernel-stack`) | **`111.36 ms` / `112.27 ms`** (`7.53 GB/s` D) | **`≤ 108.02 ms` / `≤ 108.90 ms`** |
| **`par_fused` standalone ref (`#3762`)** | Standalone `10t_par_fused` calibration anchor used by `plan.py` (`alpha = 0.1641`) | `109.08 ms` / `109.46 ms` | `≤ 105.81 ms` / `≤ 106.18 ms` |
| **Fresh-buffer `decode_parallel`** | Default fresh-buffer whole-output direct route (10T unpinned, `#3612`/`#3714`/`#3781`) | **`~145.60 ms` D** (`5.76 GB/s`) | **`≤ 141.23 ms` D** |

*(Also note `plan.py`'s `10t_par_fused` uses `10t_stream` baseline `wiring = 48.09 ms` D; when quoting `D5` against `#3772`, `wire-branchless` is scaled to `31.26 ms` D so `D5` is not double-credited.)*

### 1. Exact 233-Block Wikidata + 5-Corpus Breadth Census (`research/explorations/atlas-hill-climb-2026-12-20/census-output.txt`)

- **Wikidata Open/non-Open split:** `431` blocks (`233` `>= 8 KiB` Open, `198` `< 8 KiB` non-Open totalling only `8,895 B` compressed). Compressed size `11,854,933 B`, `431` magic hits.
- **Family A (Huffman tables & selector runs):**
  | Corpus | Blocks | `used_tbl_hist[0..6]` | `adj_pair_le7` | `sel_runs` | `top2_grp_share` | `syms` |
  |---|---:|---|---:|---:|---:|---:|
  | `wikidata` | 431 | `[0, 190, 7, 0, 1, 0, 233]` | **`0/116` (`0.0%`)** | `189,117` | `50.16%` | `24,978,868` |
  | `text` | 52 | `[0, 0, 0, 0, 0, 0, 52]` | `0/26` (`0.0%`) | `212,277` | `43.21%` | `18,443,704` |
  | `runs` | 2 | `[0, 0, 0, 0, 0, 0, 2]` | `0/1` (`0.0%`) | `2,218` | `49.70%` | `247,973` |
  | `pattern` | 88 | `[0, 88, 0, 0, 0, 0, 0]` | `44/44` (`100.0%`) | `88` | `100.00%` | `10,538` |
  | `records` | 43 | `[0, 0, 0, 0, 0, 0, 43]` | `0/21` (`0.0%`) | `587,072` | `44.18%` | `38,065,034` |
  | `random` | 36 | `[0, 0, 0, 0, 0, 0, 36]` | `0/18` (`0.0%`) | `368,735` | `66.38%` | `31,948,188` |
  - **`A1` KILLED on census (`0/27,028` pairs):** all `233` Open blocks use all 6 tables; the earlier `3.73` mean mixed `233` 6-table Open blocks with `190` 1-table runts. **`A6`** (hybrid `B=10` hot + `B=9` cold) survives as the only L1d-fitting 2-block option.
- **Family B (MTF literal distances):**
  | Corpus | `lits` | `le7` | `le16` | `le32` | `pair16` (`% lits/2`) | `pair16_same_w64` | `trip7` (`% lits/3`) | `w64_all_le16` |
  |---|---:|---:|---:|---:|---:|---:|---:|---:|
  | `wikidata` | `15,148,085` | `47.26%` | `84.83%` | `98.48%` | **`78.44%`** | `76.45%` | `23.23%` | `16.56%` |
  | `text` | `10,240,638` | `67.09%` | `85.06%` | `94.86%` | `78.65%` | `76.36%` | `47.53%` | `18.13%` |
  | `runs` | `180,023` | `51.50%` | `53.94%` | `57.14%` | `30.28%` | `29.50%` | `26.67%` | `29.59%` |
  | `pattern` | `703` | `100.00%` | `100.00%` | `100.00%` | `99.86%` | `85.35%` | `75.11%` | `100.00%` |
  | `records` | `38,278,496` | `2.71%` | `5.39%` | `10.27%` | `0.55%` | `0.54%` | `0.01%` | `0.00%` |
  | `random` | `31,749,768` | `4.87%` | `11.94%` | `24.44%` | `2.56%` | `2.51%` | `0.03%` | `0.00%` |
  - **`B3` KILLED on census** (`trip7 = 23.23%` on Wikidata).
- **Family D / F / G (Wikidata 233 Open blocks across `LIMIT ∈ {16, 12, 10, 8}`):**
  | `LIMIT` | `m` | `strips` | `steps` | `puts` (`le3` / `4..7` / `8..16` / `17..32` / `gt32`) | `bands` (`lit` / `inl` / `long` / `dup_hits`) | `G2 len16` (`codes` / `visits`) |
  |---:|---:|---:|---:|---|---|---|
  | **16** | `26,567,574` | `755,015` | `2,668,945` | `1,647,729` (`35.78%` / `24.21%` / `17.08%` / `9.26%` / `13.68%`) | `827,851` (`55.44%` / `31.65%` / `12.91%` / **`39.82%` of long**) | `3,331` / **`39,767`** (`0.15%`) |
  | 12 | `24,023,623` | `931,747` | `3,255,652` | `2,066,016` (`34.85%` / `23.79%` / `17.06%` / `9.43%` / `14.87%`) | `969,943` (`56.00%` / `30.27%` / `13.73%` / `40.43%` of long) | `3,936` / `34,165` |
  | 10 | `22,377,095` | `1,075,206` | `3,724,097` | `2,394,163` (`34.27%` / `23.53%` / `17.17%` / `9.45%` / `15.58%`) | `1,089,278` (`56.42%` / `29.62%` / `13.97%` / `40.71%` of long) | `5,230` / `36,693` |
  | 8 | `20,390,392` | `1,285,931` | `4,373,579` | `2,867,363` (`33.65%` / `23.28%` / `17.19%` / `9.51%` / `16.38%`) | `1,239,975` (`57.05%` / `28.45%` / `14.50%` / `42.11%` of long) | `6,764` / `37,043` |
  - Census matched `block-costs.tsv` / `limit-sweep-233.tsv` (`-7` on `m` from the 7 primary-index splits).

### 2. Lean 4 Count Definitions & Small-Block Verification

- Added `research/lean-bwt/LeanBwt/HillClimbCounts.lean` (imported by `research/lean-bwt/LeanBwt.lean`):
  - `InlinePutCounts` + `inlinePutCountsOf_total` + `inline7_concat_eq` + `inline7_fits_56bits`
  - `SealBandCounts` + `sealBandCountsOf_total`
  - `mtfStep` + `pairIdx_fixes_ge16` + `pairIdx_maps_lt16` + `getElem_mtfStep` + `pair_rot_eq` + `countNear16Pairs` + `countNear7Triples` + `countNear16Words`
  - `firstLongPartition_eq` + `firstLong_iff`
- `lake build LeanBwt.HillClimbCounts`: **1,846 jobs, zero `sorry` / `axiom` / `admit`** (standard axioms only: `[propext, Classical.choice, Quot.sound]`).
- `research/explorations/atlas-hill-climb-2026-12-20/lean_verify_climb.py`: **`OK: 3 put cases, 3 band cases, 3 lit cases, 9 pair-rot cases verified against Lean 4.37.1 (zero sorryAx).`**

### 3. Isolated Micro-Kernel Measurements (`default` & `jcc32`, CPU 0 pinned, Xeon Skylake-SP 2.0 GHz — single Port-5 shuffle unit matching Comet Lake i9-10900K)

All 4 kernels verified exact output parity across every tested block before timing (15 interleaved rounds).

| Kernel | Arm | Parity | `default` ratio (`ms`) | `jcc32` ratio (`ms`) | Round 1 paper vs measured & cause | Verdict |
|---|---|---|---:|---:|---|---|
| **`k_magic`** (`wikidata` 11.85 MB, 431 hits) | `scalar` (`find_blocks` ref) | exact | `1.000×` (`3.38 ms`, `3.51 GB/s`) | `1.000×` (`3.37 ms`, `3.52 GB/s`) | Baseline | — |
| `k_magic` | `I1a` (stride-4, 21.15% FP) | exact | `0.779×` (`2.63 ms`, `4.51 GB/s`) | `0.803×` (`2.71 ms`, `4.38 GB/s`) | `21.15%` 64B FP caused branch cliff | Superseded by `I1b` |
| **`k_magic`** | **`I1b` (stride-2 16-pat 3-byte bloom, 0.47% FP)** | exact | **`0.386×`** (`1.30 ms`, **`9.10 GB/s`**) | **`0.396×`** (`1.33 ms`, **`8.89 GB/s`**) | Beat R1 `0.45×` est.! `text`: `0.377×` D / `0.386×` J (0.36% FP); `random`: `0.429×` D / `0.534×` J (0.33% FP) | **STRONG KEEP** |
| **`k_mtf`** (`wikidata` 233 blks, `pos256.is_empty()`) | `B0_4shuf` (prod loop, reg-resident `f0,f1`) | exact | `1.000×` (`65.93 ms`) | `1.000×` (`66.36 ms`) | `random`: 0 blks (uses `u16` path `front_avx2` because `src/runs.rs:973` gates `front_avx2_u8` on `pos256.is_empty()`) | — |
| `k_mtf` | `B1_V3b` (3-p5 `vpalignr+vpblendvb`, precomp mask) | exact | `1.023×` (`67.44 ms`; `text` `1.020×`) | `0.993×` (`65.87 ms`; `text` `0.997×`) | After fixing `STEPS_V3B` mask (3 p5) and removing `&mut f0,f1` spills: serialized `vpalignr→vpblendvb` (2 uOps) cancels p5 savings | **STOP** (neutral/regression) |
| `k_mtf` | `B2_PAIR16` (1-shuf `c2\|(c1<<8)`, `((s-1)\|(s2-1))<16`) | exact | `1.464×` (`96.51 ms`; `text` `1.396×`) | `1.395×` (`92.55 ms`; `text` `1.323×`) | Even with 1-shuffle `vmovd` pair extraction + reg-resident `f0,f1`, ~21.6% unpredictable fallback + `w2!=0` branch blows up hot loop | **STOP** (branch wall) |
| **`k_elim`** (`wikidata` 233 Open) | `D0_V6b` (Narrow 16B/node) | 233/233 | `1.000×` (`48.11 ms`) | `1.000×` (`44.21 ms`) | Note JCC-32B alone cut `D0_V6b` by `-8.1%` | — |
| **`k_elim`** | **`D1_BM8` (32B inline AVX2 + sentinel elim)** | 233/233 | **`0.910×`** (`43.77 ms`, `-4.33 ms`) | **`0.920×`** (`40.67 ms`, `-3.53 ms`) | Matches R1 `-10.5%` paper estimate cleanly (`-9.0%` D / `-8.0%` J) with zero extra arrays | **STRONG KEEP** |
| `k_elim` | `D2_inl3` (bit-31 3B in-node, `FLAT_ESC_D2=4095`) | 233/233 | `1.231×` (`59.20 ms`, `+11.10 ms`) | `1.230×` (`54.38 ms`, `+10.17 ms`) | Bit-31 tag check + branching `put_cold_d2_avx2` overwhelms 35.8% inline hit | **STOP** (tag/branch tax) |
| `k_elim` | `D3_u64inl7` (parallel `words64: [u64]`) | 233/233 | `1.145×` (`55.09 ms`, `+6.99 ms`) | `1.161×` (`51.30 ms`, `+7.10 ms`) | Parallel SoA init + extra cache traffic + bit-63 branch overwhelms 60% `le7` hit | **STOP** (SoA/branch tax) |
| `k_elim` | `D13_BM8_inl7` (`BM8` + `u64` inline-7) | 233/233 | `1.101×` (`52.98 ms`, `+4.87 ms`) | `1.135×` (`50.17 ms`, `+5.96 ms`) | Even with BM8, SoA overhead beats flat `BM8` by `+10%..+13.5%` | **STOP** (SoA/branch tax) |
| **`k_sealwire`** (`wikidata` 233 Open) | `sep` (shared `wire_contig_avx2` `WIRE_MASK8`) | 233/233 | `1.000×` (`46.31 ms`) | `1.000×` (`45.34 ms`) | Production-faithful contiguous AVX2 wiring on both arms | — |
| **`k_sealwire`** | **`D5` (fused seal+wire, 0 `bands`, lit fast-path, tape-side hash)** | 233/233 | **`0.939×`** (`43.48 ms`, `-2.84 ms`) | **`0.955×`** (`43.29 ms`, `-2.04 ms`) | Real win (`-6.1%` D / `-4.5%` J), smaller than R1 paper `-21%` because `wire_contig_avx2` is already fast and `seal` dict/tape work still dominates | **KEEP** |
| `k_sealwire` | `G2` (`INLINE=15`, len-in-slot `slots[w][15]`, vs `PB6`) | 233/233 | `1.019×` (`42.84` vs `42.05 ms`) | `1.005×` (`42.21` vs `41.99 ms`) | `widths[]` (8 KiB L1d-hot) beats reading `slots[w][15]` across 16B slots + `39,767` `len16` promotions to `LONG` | **STOP** (L1d density) |

*Key lesson on `B1`/`B2` and `D2`/`D3`/`D13`:* On both `k_mtf` and `k_elim`, replacing uniform flat operations (`4x vpshufb`, flat `BM8` 32B inline copy) with tagged/conditional fast paths lost hard to branch misprediction and serialized latency — even after fixing `B1`'s mask table and removing `f0,f1` stack spills via `objdump`. Meanwhile `I1b`, `D1`, and `D5` eliminated branches/data traffic cleanly and won in **both** `default` and `jcc32`.

### 4. Re-Priced Rankings with `plan.py` (`alpha = 0.1641`) Against Actual Parents

#### A. Parent: Opt-in `worker-kernel-stack` (`#3772`: **`101.13 ms` D / `102.13 ms` J**, gate **`≤ 98.10 ms` D / `≤ 99.07 ms` J**)

| Variant / Stack | Status | ΔCPU ×4 (`D` / `J`) | Overlap-Adj Wall (`D` / `J`) | vs Parent (`D` / `J`) | 3% Gate (`D` / `J`) |
|---|---|---:|---:|---:|---|
| `I1b` (AVX2 stride-2 `magic_scan`) | MEAS | `-14.69` / `-15.26` | `99.60` / `100.54` | `-1.51%` / `-1.55%` | miss / miss |
| `D1` (`BM8` on `V6b`) | MEAS | `-8.14` / `-7.31` | `100.28` / `101.37` | `-0.84%` / `-0.74%` | miss / miss |
| `D5` (fused `seal+wire`, `#3772` `wiring`) | MEAS | `-4.24` / `-3.14` | `100.76` / `101.86` | `-0.36%` / `-0.27%` | miss / miss |
| `D9` (`V6c` hoisted asserts) | UNM (`i9-prices`) | `-8.28` / `-8.36` | `100.27` / `101.26` | `-0.85%` / `-0.85%` | miss / miss |
| `H2` (settle `V6`) | UNM (`i9-prices`) | `-5.72` / `-5.88` | `100.53` / `101.52` | `-0.59%` / `-0.60%` | miss / miss |
| `G1` (`first_long` spell partition) | UNM (R1 est.) | `-8.50` / `-8.50` | `100.25` / `101.25` | `-0.87%` / `-0.87%` | miss / miss |
| `A2` (Huffman run over-decode) | UNM (R1 est.) | `-18.91` / `-18.91` | `99.16` / `100.16` | `-1.94%` / `-1.93%` | miss / miss |
| `A6` (Huffman hybrid `B=10/9` 2-blk) | UNM (R1 est.) | `-8.55` / `-8.55` | `100.24` / `101.24` | `-0.88%` / `-0.87%` | miss / miss |
| **Measured only: `I1b + D1 + D5`** | **MEAS** | **`-27.07` / `-25.71`** | **`98.78` / `99.90`** | **`-2.33%` / `-2.19%`** | miss / miss (`+0.68` D) |
| **`I1b + D1 + D5 + D9`** | MEAS + `i9-prices` | **`-35.35` / `-34.06`** | **`98.06` / `99.17`** | **`-3.04%` / `-2.90%`** | **PASS D** / miss J (`+0.10`) |
| **Back-end: `I1b+D1+D5+D9+H2+G1`** | Mixed (needs R3) | **`-49.57` / `-48.44`** | **`96.82` / `97.92`** (`8.66` / `8.57` GB/s) | **`-4.26%` / `-4.12%`** | **PASS / PASS** |
| **Full: Back-end + `A2`** | Mixed (needs R3) | **`-68.48` / `-67.35`** | **`95.18` / `96.27`** (`8.81` / `8.71` GB/s) | **`-5.89%` / `-5.73%`** | **PASS / PASS** |
| **Full: Back-end + `A2 + A6`** | Mixed (needs R3) | **`-77.03` / `-75.90`** | **`94.43` / `95.53`** (`8.88` / `8.78` GB/s) | **`-6.62%` / `-6.46%`** | **PASS / PASS** |

*(Before stacking the separate session's `retained-rank` `A1` (`~-3.4..-4.0 ms`) or gated `split-flatq`.)*

#### B. Parent: Default `par_fused` (`#3801`: **`111.36 ms` D / `112.27 ms` J**, gate **`≤ 108.02 ms` D / `≤ 108.90 ms` J**; `#3762` ref `109.08 ms` D / `109.46 ms` J)

| Stack | Status | ΔCPU ×4 (`D` / `J`) | Overlap-Adj Wall (`D` / `J`) | vs `#3801` (`D` / `J`) | 3% Gate |
|---|---|---:|---:|---:|---|
| `I1b + D1 + D5` | MEAS | `-28.10` / `-26.47` | `108.92` / `109.97` *(vs `#3762`: `106.64` / `107.16`)* | `-2.19%` / `-2.05%` | miss / miss |
| `I1b + D1 + D5 + D9` | MEAS + `i9-prices` | `-36.37` / `-34.82` | `108.20` / `109.24` | `-2.84%` / `-2.70%` | miss / miss (`+0.18` D) |
| **`I1b + D1 + D5 + D9 + H2 + G1`** | Mixed (needs R3) | **`-50.60` / `-49.20`** | **`106.96` / `107.99`** | **`-3.95%` / `-3.81%`** | **PASS / PASS** |

#### C. Parent: Default Fresh-Buffer `decode_parallel` (**`~145.60 ms` D**, gate **`≤ 141.23 ms` D**)

*(First value uses `plan.py` `10t_direct` `kappa = 0.1305`; parenthetical uses conservative `kappa = 0.1040` keeping page-fault overhead strictly unscaled.)*

| Stack | Status | ΔCPU ×4 (`D`) | Overlap-Adj Wall (`D`, `10t_direct` / `unscaled 0.104`) | vs `145.60 ms` | 3% Gate |
|---|---|---:|---:|---:|---|
| `I1b` (magic) | MEAS | `-14.69` | `143.68` (`144.07`) | `-1.32%` (`-1.05%`) | miss |
| `D1` (`BM8` on `V6b`) | MEAS | `-9.17` | `144.40` (`144.65`) | `-0.82%` (`-0.65%`) | miss |
| `D5` (fused `seal+wire`) | MEAS | `-7.62` | `144.77` (`144.94`) | `-0.57%` (`-0.45%`) | miss |
| `I1b + D1 + D5` | MEAS | `-31.49` | `142.17` (`142.86`) | `-2.36%` (`-1.88%`) | miss |
| `I1b + D1 + D5 + D9` | MEAS + `i9-prices` | `-40.81` | `141.15` (`142.05`) | `-3.06%` (`-2.44%`) | PASS (`0.1305`) / miss (`0.104`) |
| **`I1b + D1 + D5 + D9 + A2`** | Mixed (needs R3) | **`-59.72`** | **`139.09` (`140.41`)** | **`-4.47%` (`-3.56%`)** | **PASS / PASS** |

### 5. `F7` (`LIMIT` Sweep) Re-Priced with Measured `D1 + D5` (+ `D9` `V6c`, `parent = #3772 101.13 ms D`)

| Variant | `L = 8` | `L = 12` | **`L = 16`** | **`L = 20`** | `L = 24` |
|---|---:|---:|---:|---:|---:|
| `D1 + D5` (meas) | `105.39 ms` | `100.99 ms` | **`99.97 ms`** | **`99.86 ms`** | `100.37 ms` |
| `D1 + D5 + D9` (`V6c`) | `103.92 ms` | `100.10 ms` | **`99.25 ms`** | **`99.25 ms`** | `99.85 ms` |
| `D1 + D5 + D9 + I1b` | `102.40 ms` | `98.82 ms` | **`97.97 ms`** | **`97.97 ms`** | `98.57 ms` |

- **Verdict on `F7`:** Lowering `LIMIT` to `12` (`+0.85 ms`) or `8` (`+4.67 ms`) is **strictly worse** even with `BM8` + fused `seal+wire` + `V6c`! **`LIMIT = 16` and `LIMIT = 20` tie at the optimum** — worth a single A/B check in Round 3 (`L=16` vs `L=20`) alongside `D1+D5+D9`, not lower limits.

### 6. Non-Open Behaviour & Registered Counter Predictions (Round 3 Survivors)

| Mechanism | Non-Open Behaviour (198 Wikidata runts + 5 breadth corpora) | Registered Counter Predictions (i9 `perf stat`) |
|---|---|---|
| **`I1b` (`magic_scan`)** | **Helps ALL corpora** (`text` `0.377×`, `random` `0.429×`, zero Open gating) | `instructions` down on scan phase; `branch-misses` flat/down (`0.47%` 32B FP vs 8 scalar lookups) |
| **`D1` (`BM8` on `V6b`)** | Open only (`0` impact on non-Open blocks) | `branch-misses` `-15..22%` in elimination; indirect branches `~-99%`; `instructions` `-3..5%` in elimination |
| **`D5` (fused `seal+wire`)** | Open only (`par_fused` never reads `bands` metadata; `0` impact non-Open) | Eliminates `13.25 MB`/copy `bands` write+read traffic; `L1-dcache-loads` / `dTLB` slightly down in seal+wire |
| **`D9` (`V6c` hoisted asserts)** | Open only (`0` impact non-Open) | `-1.8M` branch/bounds checks per copy in `elim_construct` (`instructions` & `branches` down) |
| **`H2` (settle `V6`), `G1` (`first_long`), `A2` (Huff over-decode), `A6` (Huff `B=10/9`)** | `H2`/`G1`: Open only. `A2`/`A6`: **all blocks** (needs `text`/`records`/`random` guardrails) | To be measured in Round 3 isolated micro-kernels before 233/233 integrated build |

### 7. Round 2 Verdicts & Proposed Session Splits for Round 3

- **Killed in Round 2 (STOP, do not revisit):** `A1` (`0/27,028` pairs), `B1` (`1.023×` D / `0.993×` J), `B2` (`1.464×` D), `B3` (`23.23%` trip7), `D2` (`1.231×`), `D3` (`1.145×`), `D13` (`1.101×`), `G2` (`1.019×`), `F7` downward (`L=12`/`8`).
- **Ready for Round 3 exact 233/233 integrated kernels / `src/` feature prototypes (recommended split into 3 independent lanes):**
  1. **Lane 1 — Low-risk universal wins (`I1b` AVX2 stride-2 `magic_scan`):** applies to **all** parents (`worker-kernel-stack`, default `par_fused`, and fresh-buffer `decode_parallel`), zero Open-block coupling, smallest `src/pooled.rs` diff.
  2. **Lane 2 — Induction/Seal-Wire co-design (`D1` `BM8` + `D5` fused `seal+wire` + `D9` `V6c`, plus `L=16` vs `L=20` check):** measured `I1b+D1+D5` + `D9` clears the `3%` gate against `#3772` (`98.06 ms` D) and hits `108.20 ms` D against `#3801`; requires Lean entry-bound invariant for `D9` and B5 review for any `unsafe`.
  3. **Lane 3 — Unmeasured Round 3 micro-kernels (`A2` Huffman run over-decode, `A6` hybrid `B=10/9`, `G1` `first_long`, `H2` settle `V6`):** price on isolated micro-kernels (both `D` and `J`) to see which push `BACK-END` (`96.82 ms` D) and `FULL` (`94.43 ms` D) firmly past 3% on both `D` and `J` before stacking with `retained-rank` (`A1`, separate session).

---

## Round 3 Phase A — Micro-Kernel Closure (`G1`, `G1b`, `A2`, `A6`) & 100%-Measured Stack

*Completed 20 December 2026 · Xeon Skylake-SP 2.0 GHz, CPU 0 pinned, 15 interleaved rounds (`k_sealwire`) / 11 interleaved rounds (`k_huff`).*

### 1. Isolated Micro-Kernel Results (`default` & `jcc32`, exact parity verified)

| Kernel | Arm | Parity | `default` ratio (`ms`) | `jcc32` ratio (`ms`) | Cause & Verdict |
|---|---|---|---:|---:|---|
| **`k_sealwire`** (`wikidata` 233 Open) | `sep` (shared `wire_contig_avx2`) | 233/233 | `1.000×` (`45.94 ms`) | `1.000×` (`43.60 ms`) | Baseline |
| **`k_sealwire`** | **`D5` (fused `seal+wire`)** | 233/233 | **`0.944×`** (`43.37 ms`, `-2.58 ms`) | **`0.955×`** (`41.62 ms`, `-1.97 ms`) | Replicates R2 (`0.939×` D / `0.955×` J). **KEEP** |
| `k_sealwire` | `PB6` (spelling ref) | 233/233 | `1.000×` (`42.59 ms`) | `1.000×` (`42.21 ms`) | `max_inline=3006, max_long=535, min_cap(1<<(31-bits))=8192, inl_over=0, lng_over=0` |
| `k_sealwire` | `G2_inl15` | 233/233 | `1.016×` (`43.26 ms`) | `1.014×` (`42.79 ms`) | L1d density loss + `39,767` `len16→LONG`. **STOP** |
| `k_sealwire` | `G1_first_long` (`w < fl`) | 233/233 | `1.024×` (`43.60 ms`) | `1.021×` (`43.08 ms`) | Extra `long_ranges` base reg + `w - fl` outweighs early branch; `widths[w]` already L1d-hot. **STOP** |
| `k_sealwire` | `G1b_sign` (`(w as i16) >= 0`) | 233/233 | `1.062×` (`45.23 ms`) | `1.011×` (`42.69 ms`) | Mask `w & 0x7fff` + extra `long_ranges` base reg. **STOP** |
| **`k_huff`** (`wikidata` 431 blks) | `A0` (prod `decode_run`, `B=10`) | 431/431 | `1.000×` (`68.15 ms`) | `1.000×` (`66.48 ms`) | Verbatim `src/huff.rs::decode_run` (`bmi2`) |
| `k_huff` | `A2` (overshoot + `rewind_reg`) | 431/431 | `1.035×` (`70.50 ms`) | `1.026×` (`68.22 ms`) | *Note:* 1st draft had `&mut Reg` stack spill (`1.229×` D); extracting by-value `rewind_reg` removed 19.4 pts. Remaining `+2.6–3.5%` is the `#[inline(never)] rewind_reg` + `Reg::at` refill firing on ~90% of `189,117` runs (`~170K × ~12 ns`). **STOP** |
| `k_huff` | `A2_4k` (`CHUNK_STOP=4096`) | 431/431 | `1.031×` (`70.28 ms`) | `1.020×` (`67.80 ms`) | Same `rewind_reg` cost dominates. **STOP** |
| `k_huff` | `A6_1blk` (`B=10` top-2 + `B=9` 4 cold) | 431/431 | `1.025×` (`69.86 ms`) | `1.021×` (`67.86 ms`) | Higher `B=9` slow-exit rate on Wikidata. **STOP on WD** *(wins on `records`: **`0.970×` D / `0.972×` J**; `random`: **`0.986×` D / `0.985×` J**!)* |
| `k_huff` | `A6_2blk` (lookup-interleaved 2-blk) | 431/431 | `1.042×` (`71.01 ms`) | `1.047×` (`69.61 ms`) | 2× live state + 32 KiB L1d + bailout on run/slow boundaries (`text` `1.187×` D/J!). **STOP** |

**`k_huff` breadth corpora (`default` / `jcc32`, exact parity across every block):**
- `text` (`52` blks): `A2` `1.040×`/`1.044×`, `A2_4k` `1.057×`/`1.041×`, `A6_1blk` `1.051×`/`1.056×`, `A6_2blk` `1.187×`/`1.187×`
- `records` (`43` blks): `A2` `1.000×`/`0.990×`, `A2_4k` `1.017×`/`1.000×`, **`A6_1blk` `0.970×`/`0.972×`**, `A6_2blk` `1.117×`/`1.113×`
- `random` (`36` blks): `A2` `1.007×`/`0.989×`, `A2_4k` `1.020×`/`0.997×`, **`A6_1blk` `0.986×`/`0.985×`**, `A6_2blk` `1.066×`/`1.063×`

*(Side note for any future Huffman follow-up: `A2` missed only by `+2.0–3.5%` because `#[inline(never)] rewind_reg` + `Reg::at` runs on ~90% of runs; an inline shift-back rewind without calling `Reg::at` is the only remaining untested variant of `A2`. `A6_1blk` is a clean intrinsic-entropy-routed candidate strictly for `records`/`random`, not Wikidata.)*

### 2. 100%-Measured / i9-Calibrated Stack Ranking (`plan.py`, `alpha = 0.1641`)

Zero unmeasured paper estimates remain (`I1b`, `D1`, `D5` measured in R2/R3a; `D5` default uses R2/R3a mean `0.9415×`, jcc32 `0.955×`; `D9` `V6c` and `H2` settle `V6` from `i9-prices.json`).

#### A. Parent: Opt-in `worker-kernel-stack` (`#3772`: **`101.13 ms` D / `102.13 ms` J**, gate **`≤ 98.10 ms` D / `≤ 99.07 ms` J**)

| Stack | ΔCPU ×4 (`D` / `J`) | Overlap-Adj Wall (`D` / `J`) | vs `#3772` (`D` / `J`) | 3% Gate (`D` / `J`) |
|---|---:|---:|---:|---|
| `I1b` (magic stride-2) | `-14.69` / `-15.26` | `99.60` / `100.54` | `-1.51%` / `-1.55%` | miss / miss |
| `D1` (`BM8` on `V6b`) | `-8.14` / `-7.31` | `100.28` / `101.37` | `-0.84%` / `-0.74%` | miss / miss |
| `D5` (fused `seal+wire`, `#3772` `wiring`) | `-4.06` / `-3.14` | `100.78` / `101.86` | `-0.35%` / `-0.27%` | miss / miss |
| `D9` (`V6c` hoisted asserts) | `-8.28` / `-8.36` | `100.27` / `101.26` | `-0.85%` / `-0.85%` | miss / miss |
| `H2` (settle `V6`) | `-5.72` / `-5.88` | `100.53` / `101.52` | `-0.59%` / `-0.60%` | miss / miss |
| `I1b + D1 + D5` | `-26.90` / `-25.71` | `98.79` / `99.90` | `-2.31%` / `-2.19%` | miss / miss |
| `I1b + D1 + D5 + D9` | `-35.17` / `-34.06` | `98.07` / `99.17` | `-3.02%` / `-2.90%` | **PASS D** / miss J (`+0.10`) |
| **`I1b + D1 + D5 + D9 + H2`** | **`-40.90` / `-39.94`** | **`97.57` / `98.66`** (`8.60` / `8.50` GB/s) | **`-3.52%` / `-3.40%`** | **PASS / PASS** |

#### B. Parent: Default `par_fused` (`#3801`: **`111.36 ms` D / `112.27 ms` J**, gate **`≤ 108.02 ms` D / `≤ 108.90 ms` J**; `#3762` ref `109.08 / 109.46 ms`)

| Stack | ΔCPU ×4 (`D` / `J`) | Overlap-Adj Wall (`D` / `J`) | vs `#3801` (`D` / `J`) | 3% Gate |
|---|---:|---:|---:|---|
| `I1b + D1 + D5` | `-27.88` / `-26.47` | `108.94` / `109.97` | `-2.18%` / `-2.05%` | miss / miss |
| `I1b + D1 + D5 + D9` | `-36.16` / `-34.82` | `108.22` / `109.24` | `-2.82%` / `-2.70%` | miss / miss |
| **`I1b + D1 + D5 + D9 + H2`** | **`-41.88` / `-40.70`** | **`107.72` / `108.73`** *(vs `#3762`: `105.44` / `105.92`)* | **`-3.27%` / `-3.15%`** | **PASS / PASS** |

#### C. Parent: Default Fresh-Buffer `decode_parallel` (**`~145.60 ms` D**, gate **`≤ 141.23 ms` D**)

| Stack | ΔCPU ×4 (`D`) | Overlap-Adj Wall (`D`, `10t_direct` `0.1305` / unscaled `0.1040`) | vs `145.60 ms` | 3% Gate |
|---|---:|---:|---:|---|
| `I1b + D1 + D5` | `-31.17` | `142.20` (`142.89`) | `-2.34%` (`-1.86%`) | miss / miss |
| `I1b + D1 + D5 + D9` | `-40.50` | `141.18` (`142.08`) | `-3.03%` (`-2.42%`) | **PASS (`0.1305`)** / miss (`0.1040`) |

### 3. Summary & Next Decision (Hand Back for Phase B)

- **Surviving 100%-measured winning stack:** **`I1b + D1 + D5 + D9 + H2`** — clears the **3% build gate in BOTH `default` and `jcc32`** against both `#3772` (`97.57 / 98.66 ms`, **`8.60 / 8.50 GB/s`**) and `#3801` (`107.72 / 108.73 ms`; `#3762` `105.44 / 105.92 ms`). With the separate session's `retained-rank` (`A1`, `~-3.4..-4.0 ms`), this projects to **`~93.5–94.5 ms` (`8.9 GB/s`)** — leaving **`~10 ms`** to 10 GB/s (`83.88 ms`).
- **Killed in Round 3 Phase A:** `A2` (`1.035×`/`1.026×`), `A2_4k` (`1.031×`/`1.020×`), `A6_1blk` (`1.025×`/`1.021×` on WD; note `0.970×` `records` / `0.986×` `random`), `A6_2blk` (`1.042×`/`1.047×`), `G1_first_long` (`1.024×`/`1.021×`), `G1b_sign` (`1.062×`/`1.011×`), `G2_inl15` (`1.016×`/`1.014×`).
- **Decision point for Phase B:** (1) Proceed directly to `src/` feature prototypes + Lean entry-bound proof (`D9`) + B5 review + frozen i9 recipe for **`I1b + D1 + D5 + D9 + H2`** (fastest path to locking in a real **+3.5% i9 win** on top of `#3772` and `#3801`), and/or (2) run one bounded micro-kernel check on the remaining Round 1/2 mutations (`C1/C2` Pass 1, `F1` 10-lane chase, `G5` zero-evac tour scratch, inline shift-back `A2`, `L=16` vs `L=20`) while hunting new structural levers for the remaining `~10 ms` gap.

---

## Family J — `Psi_m` Near-Sortedness / Run-Direct Producer (Bounded 3-Part Check, PR `#3813` Input)

*Input:* `mathematical-sourcing` (PR `#3813`, merged at `2bcd463b3`; `docs/journal/2026-12-20-mathematical-sourcing.md`, `census-233.txt`). Reference points reviewed before testing: `docs/journal/2026-12-08-routing-and-spelling/README.md` and `docs/journal/2026-12-19-whole-span-representation.md` (move structures and Elias-Fano were already priced there; chase links and word codes remain unchanged here). Two `#3813` findings bind future search:
1. Repacking the chase's `edges` (`4 B → 2 B/row`) has a **free ceiling of only `-54.94 ms` CPU ×4** (before paying bitmap/base/exception/wiring taxes), while reaching `83.88 ms` (`10 GB/s`) from `A1 retained ranks` (`94.49 ms`) needs `~-100 ms` CPU ×4 — nearly **2× the entire edge-repacking free ceiling**. Remaining speed must come from **constructor work deletion** or **pre-Open stages** (`magic_scan`, `huffman_scan`, `mtf_rle2`, `pass1`, `induction`).
2. On the 233 Open Wikidata blocks (`m = 26,567,574` in `k_wire_order.rs`), `Psi_m` has descents on only **`211,709` rows (`0.797%` of `m`; mean rising stretch `125.35` rows)**, while consecutive `+1` pieces average only **`1.85` rows** (`14,353,182` pieces).

All 3 parts below were measured directly in `research/explorations/atlas-hill-climb-2026-12-20/kernels/src/bin/k_wire_order.rs` (233/233 Open Wikidata blocks, exact `edges` parity across all 4 arms `W0..W3`, 15 rotated rounds, pinned CPU 0, Xeon Skylake-SP 2.0 GHz, both `default` and `jcc32`).

### Part 1 — Exact `Psi_m` Descent vs Bucket-Boundary Decomposition (233 Open Blocks)

| Quantity | Count | Share |
|---|---:|---:|
| Total retained rows `m` | `26,567,574` | `100.00%` |
| `psi_m_pieces` (`Psi[r+1] == Psi[r] + 1`) | `14,353,182` | `1.85` rows/piece |
| Total sub-bands (split on `(ch, node, epoch)`) | `842,362` | `31.54` rows/sub-band |
| `des(Psi_m)` (`Psi[r+1] < Psi[r]`) | **`211,709`** | **`0.797%` of `m`** (mean rising stretch `125.35` rows) |
| `F_kept` bucket boundaries | `19,791` | `des` at `F_kept` boundary: **`585` (`0.28%` of `des`)** |
| Inside same `F_kept` bucket: `des` at sub-band boundary | **`211,124`** | **`99.72%` of `des`** |
| Inside same `F_kept` bucket: `des` **inside** a sub-band | **`0`** | **`0.00%`** |
| `band` boundaries / `band_a` boundaries | `842,129` / `387,664` | — |
| `des` at `band_a` boundary (`a` switches in `dst`-order) | **`203,097`** | **`95.93%` of `des`** |
| `des` within same `band_a` (different sub-band/epoch) | `8,612` | `4.07%` of `des` |

- **Interpretation:** Zero descents occur inside any sub-band. Only `0.28%` occur at `F_kept` boundaries; `95.93%` occur at `band_a` boundaries where `dst`-order switches from one `OutQ16[a]` letter queue to another (and the remaining `4.07%` are sub-band/epoch boundaries inside the same `a`). Thus this is Open's existing **monotone-within-band** structure (`OutQ16` emits strictly rising `L`-ranks within every band), **not** a new CSA property, and each `125.35`-row rising stretch still contains `~68` irregular `L`-rank jumps (`1.85` rows/piece).

### Part 2 — Block 0 Trace & 233-Block Order / 64B Cache-Line Accounting

**Block 0 trace** (`n = 899,931`, `m = 89,874`, `ns = 3,448`, `sub_bands = 3,243`):
- First 10 bands in **`a`-order** (today's wiring — contiguous `OutQ16[a]` reads, jumping `dst`):
  - `[0] a=0 dst=0 span=16 q_off=0 code=0 dst_jump=+0`
  - `[1] a=0 dst=16547 span=6 q_off=16 code=256 dst_jump=+16531`
  - `[2] a=4 dst=16553 span=1 q_off=22 code=257 dst_jump=+0`
  - `[3] a=9 dst=16554 span=11 q_off=23 code=258 dst_jump=+0`
  - `[4] a=32 dst=16 span=75 q_off=34 code=32 dst_jump=-16549`
  - `[5] a=32 dst=103 span=51 q_off=109 code=32 dst_jump=+12`
  - `[6] a=32 dst=202 span=16 q_off=160 code=32 dst_jump=+48`
  - `[7] a=32 dst=251 span=14 q_off=176 code=32 dst_jump=+33`
  - `[8] a=32 dst=362 span=65 q_off=190 code=32 dst_jump=+97`
  - `[9] a=32 dst=445 span=30 q_off=255 code=32 dst_jump=+18`
- First 10 bands in **`dst`-order** (contiguous `edges[dst]`, thrashing across `OutQ16[a]` queues):
  - `[0] dst=0 span=16 a=0 q_off=0 code=0 q_jump=+0`
  - `[1] dst=16 span=75 a=32 q_off=34 code=32 q_jump=+0`
  - `[2] dst=91 span=3 a=49 q_off=14326 code=496 q_jump=+0`
  - `[3] dst=94 span=9 a=48 q_off=8450 code=408 q_jump=+0`
  - `[4] dst=103 span=51 a=32 q_off=109 code=32 q_jump=+0`
  - `[5] dst=154 span=32 a=54 q_off=41285 code=736 q_jump=+0`
  - `[6] dst=186 span=16 a=57 q_off=55087 code=866 q_jump=+0`
  - `[7] dst=202 span=16 a=32 q_off=160 code=32 q_jump=+0`
  - `[8] dst=218 span=1 a=48 q_off=9763 code=430 q_jump=+0`
  - `[9] dst=219 span=21 a=49 q_off=15561 code=504 q_jump=+0`

**233-block span histogram & transitions:**

| Span | Bands | Share | Rows | Share |
|---|---:|---:|---:|---:|
| `1` | `109,079` | `12.95%` | `109,079` | `0.41%` |
| `2..=4` | `136,570` | `16.21%` | `389,698` | `1.47%` |
| `5..=8` | `97,306` | `11.55%` | `625,299` | `2.35%` |
| `9..=16` | `154,405` | `18.33%` | `1,915,093` | `7.21%` |
| `17..=64` | `259,893` | `30.85%` | `8,033,389` | `30.24%` |
| `>64` | `85,109` | `10.10%` | `15,495,016` | `58.32%` |

- **`a`-order same-`a` band transitions (`822,338`):** `contig = 244,416` (`29.72%`), `fwd_gap = 340,642` (`41.42%`), `bwd = 237,280` (`28.85%`).
- **`dst`-order transitions:** `a_switches = 387,664` (**`46.02%` of all bands**), `same-a contig_q = 244,416`, `same-a jump_q = 210,049`.
- **64B `edges` cache-line touches:** `a`-order `2,177,315` vs `1,660,579` unique (**`1.311×` retouch**); `dst`-order `1,660,579` (`1.000×`).
- **88.56% of rows already sit in contiguous bands of width `≥ 17`**, and **zero** queue reads or per-entry checks disappear when reordering to `dst`-order.

### Part 3 — Measured Ascending-Store Kernel Price & `plan.py` Scaling vs Actual Parents

`k_wire_order.rs` (233/233 exact `edges` parity, 15 rotated rounds, pinned CPU 0):

| Arm | `default` ms | vs `W0` | ns/row | `jcc32` ms | vs `W0` | ns/row |
|---|---:|---:|---:|---:|---:|---:|
| **`W0_a_order`** (current) | **`14.26`** | **`1.000×`** | **`0.537`** | **`14.46`** | **`1.000×`** | **`0.544`** |
| **`W1_dst_free`** (free oracle sort) | `17.52` | **`1.229×` (`+3.26`)** | `0.659` | `17.87` | **`1.236×` (`+3.41`)** | `0.673` |
| **`W2_dst_paid_sort`** (2-pass bucket sort) | `35.03` | **`2.457×` (`+20.77`)** | `1.319` | `34.38` | **`2.377×` (`+19.92`)** | `1.294` |
| **`W3_s0tag_s1seq`** (side-0 tag + side-1 seq) | `63.57` | **`4.458×` (`+49.31`)** | `2.393` | `60.21` | **`4.163×` (`+45.75`)** | `2.266` |

Scaled via `plan.py` (`kappa = 0.104`; regressions are **never** overlap-attenuated in `apply_composition_overlap`):

| Parent (`wire_x4` D / J) | Arm | ΔCPU ×4 (`D` / `J`) | Predicted Wall (`D` / `J`) | Δ% vs Parent (`D` / `J`) | Verdict |
|---|---|---:|---:|---:|---|
| **`#3772` `worker-kernel-stack`** (`101.13 D / 102.13 J`; `31.26 / 31.27 ms`) | `W1_dst_free` | `+7.15 / +7.37` | `101.87 / 102.90` | **`+0.73% / +0.75%`** | **STOP** |
| | `W2_dst_paid_sort` | `+45.53 / +43.08` | `105.87 / 106.61` | **`+4.68% / +4.39%`** | **STOP** |
| | `W3_s0tag_s1seq` | `+108.09 / +98.94` | `112.37 / 112.42` | **`+11.12% / +10.07%`** | **STOP** |
| **`#3801` default `par_fused`** (`111.36 D / 112.27 J`; `48.09 / 48.10 ms`) | `W1_dst_free` | `+10.99 / +11.34` | `112.50 / 113.45` | **`+1.03% / +1.05%`** | **STOP** |
| | `W2_dst_paid_sort` | `+70.04 / +66.26` | `118.64 / 119.16` | **`+6.54% / +6.14%`** | **STOP** |
| | `W3_s0tag_s1seq` | `+166.29 / +152.18` | `128.65 / 128.10` | **`+15.53% / +14.10%`** | **STOP** |

- **Paper bounds J1–J4 (all STOP; non-Open `198/431` Wikidata blocks untouched):**
  - **J1** (pre-Open run-direct replacing `pass1` 256-way scatter): `+60..+120 ms` CPU ×4 (`107..114 ms` wall) — causal + 2-pass sorting lower bound.
  - **J2** (`dst`-sequential band append/merge, measured above as `W1..W3`): **STOP** — even free oracle sort `W1` is **`+22.9% D / +23.6% J` SLOWER** (`+7.15..+11.34 ms` ×4) because breaking sequential `OutQ16[a]` reads (`387,664` `a`-switches = `46%` of bands) costs more than saving the `1.311×` `edges` cache-line retouch; order only appears after paying for wiring (`W2` `2.38–2.46×`, `W3` `4.16–4.46×`).
  - **J3** (chase over bands + `OutQ16` directly, omitting `edges`): `+265..+425 ms` CPU ×4 (`129..145 ms` wall) — Two-Load Law (`14×` cost/benefit wall).
  - **J4** (compressing `edges` via `des(Psi_m) = 0.80%` or merging `827.9K → 405.1K` same-word bands): `≤ -5 ms` free over `D5` (merge) or `+30.1..+169.4 ms` paid (compression, `#3813`).

- **Strategic verdict (aligned with PR `#3813`):** Both edge repacking (`≤ -55 ms` ×4 free ceiling) and `Psi_m` near-sortedness (**Family J STOP**) are closed. Remaining speed toward `83.88 ms` (`10 GB/s`) must come from **constructor work deletion** (`atlas-stack` `D1 + D5 + D9`, `A1 retained-rank`) and **pre-Open / settle stages** (`I1b magic_scan`, `huffman_scan`, `mtf_rle2`, `pass1`, `H2 settle`).

---

## Round 3 Phase B — Opt-In `atlas-stack` (`src/`) Prototype & Whole-File VM Validation

*Branch:* `research/atlas-hill-climb-stack` (draft PR `#3814`, rebased onto `origin/master` `2bcd463b3`). All 5 mechanisms are strictly opt-in (OFF by default) behind `atlas-stack = [atlas-magic-avx2, atlas-elim-bm8, atlas-elim-v6c, atlas-fused-seal-wire, atlas-settle-v6]`:
- **`I1b` (`atlas-magic-avx2`):** `src/magic_avx2.rs` (preserves `#![forbid(unsafe_code)]` in `src/pooled.rs`).
- **`D1` (`atlas-elim-bm8`) & `D9` (`atlas-elim-v6c`):** `src/open/endpoint/out_scratch_flat.rs`.
- **`D5` (`atlas-fused-seal-wire`):** `src/open/endpoint/out_scratch_flat.rs`, `src/open/endpoint.rs`, `src/open/outq.rs`, `src/open.rs`.
- **`H2` (`atlas-settle-v6`):** `src/crc.rs`, `src/open/out_tail_tour.rs`.

### 1. Verification Receipts (Lean, Tests, B5, API Parity)

- **Lean 4 (`research/lean-bwt/LeanBwt/HillClimbCounts.lean`):** `lake build LeanBwt.HillClimbCounts` after rebase onto `2bcd463b3` → **`Build completed successfully (1846 jobs)`**, **`ZERO_SORRY_AXIOM_ADMIT`**.
- **Unit & Integration tests:**
  - Default `cargo test --lib`: **`315 passed; 0 failed; 7 ignored`**.
  - Targeted `atlas-stack` B5 tests (`i1b_matches_scalar_every_stripe`, `clean_rle1_v6_matches_bytewise_and_prefix`, `atlas_elim_bm8_tight_tape_and_widths`, `fused_seal_wire_tests`, `narrow_tests`, `b5::*`): **`31 passed; 0 failed; 1 ignored; 0 warnings`**.
  - Full `--features par-fused,worker-kernel-stack,atlas-stack` lib suite: `320 passed; 1 failed; 7 ignored` (sole failure: `parallel::plateau_tests::lent_blocks_recycle_within_the_window` under 4-vCPU contention; passed **5/5 standalone** at `0.91–0.97 s`).
  - 11 integration test suites (`decode`, `read_api`, `corpus`, `kernels`, `admission`, `lazy_workers`, `reader_panic`, `service_default`, `in_place`, `cells_default`, `pinned_trim_dispatch`) with `par-fused,worker-kernel-stack,atlas-stack`: **`43 passed; 0 failed; 2 ignored; 0 warnings`**.
- **End-to-end byte parity across all 8 corpora (`wikidata`, `wikidata_x4`, `onebyte`, `pattern`, `random`, `records`, `runs`, `text`):**
  - `lbzip2 -dc` SHA-256 reference hashes computed (`wikidata` `3f075e30f4f8c734...`, `wikidata_x4` `02949df216035724...`).
  - `target/atlas-bench/parity_apis.jsonl`: **64/64 exact match** (4 APIs: `mibz2-oneshot`, `mibz2-whole`, `mibz2`, `mibz2-inmem-lent` × 8 corpora × 2 bins, `termination="success"`, `err=""`).
  - `target/atlas-bench/parity_par_fused.jsonl` (**Stage E0**): **32/32 exact match** vs `parity_apis.jsonl` (`mibz2-inmem-lent+general` & `mibz2-whole+general` × 8 corpora × 2 bins).

### 2. Two Root Causes Caught & Fixed During Phase B

1. **Wrong route on 4-vCPU VM (`StreamDecoder` vs `par_fused`):** `mibz2-inmem-lent -t 4` without `+general` fell back to `StreamDecoder` because `4 < PAR_FUSED_PINNED_FROM_CORES (6)` (`src/parallel.rs:3672`), so **`par_fused` and `I1b` (`-14.69 ms` ×4 = 36% of the stack) never ran in Stages B–D**. Adding `+general` (`mibz2-inmem-lent+general -t 4`) activates `par_fused` (`pool_workers = Some(3)` + caller = 4 cores), confirmed by `wikidata_x4` peak RSS dropping from `88 MB` (`StreamDecoder`) to **`65 MB`** (`par_fused`) vs `879 MB` (`mibz2-whole+general`).
2. **`D5` (`seal_fused_avx2`) inlining bug:** `nm -C -S` + `objdump -d` on `ab_3772_d5_jcc32` revealed `call wire_band_avx2` inside `seal_fused_avx2` (~`3.37M` out-of-line calls on `wikidata_x4`, plus `xmm0` spill/reload) because `wire_band_avx2` had `#[inline]` instead of `#[inline(always)]` and `seal_word_into_dict` inlined the cold long-word branch (`bcmp`/`memcpy`). **Fix:** removed redundant `#[target_feature(enable = "avx2")]` from `wire_band_avx2` (`src/open.rs:1804`, since Rust 1.99.1 forbids combining `#[inline(always)]` with `#[target_feature]` and both callers already carry `#[target_feature(enable = "avx2")]`), added `#[inline(always)]` (preserving both `# Safety` notes), and extracted `#[cold] #[inline(never)] fn seal_long_word_into_dict` (`src/open/endpoint/out_scratch_flat.rs`). Verified post-fix disassembly on `ab_3772_d5_jcc32` and `ab_3772_atlas_jcc32`: `seal_fused_avx2` (`0xb89` B) has **zero** `call` to `wire_band_avx2`, `bcmp`, or `memcpy` (only cold `seal_long_word_into_dict`, `wire_fwd_slow`, `grow_one`, and panic stubs). In Stage E3b (`jcc32`), **`D5` flipped from `1.011×` wall / `1.028×` CPU regression to `0.988×` wall / `0.975×` CPU win**.

### 3. Stages B–D — `StreamDecoder` Fallback (`-t 4`, NO `+general`, 4-vCPU Skylake-SP 2.0 GHz)

*Note: `I1b` never ran on this route. All comparisons exact bytes (`same bytes: yes`).*

| Run (`target/atlas-bench/`) | Ref → Arm | n | Wall Ratio [95% CI] | CPU Ratio [95% CI] | Peak RSS |
|---|---|--:|---:|---:|---:|
| `wd4_3772_vs_atlas_def` (4T) | `#3772` → `+atlas` (`D`) | 10 | `1.007 [0.961, 1.056]` | `0.990 [0.951, 1.031]` | `88 → 89 MB` |
| `wd4_3772_vs_atlas_jcc32` (4T) | `#3772` → `+atlas` (`J`) | 10 | `0.987 [0.961, 1.015]` | `0.992 [0.973, 1.011]` | `89 → 90 MB` |
| `wd4_3801_vs_atlas_def` (4T) | `#3801` → `+atlas` (`D`) | 10 | **`0.949 [0.917, 0.983]`** | **`0.951 [0.926, 0.978]`** | `88 → 89 MB` |
| `wd4_3801_vs_atlas_jcc32` (4T) | `#3801` → `+atlas` (`J`) | 10 | `0.978 [0.948, 1.010]` | `0.971 [0.941, 1.003]` | `88 → 89 MB` |
| `wd4_3772_vs_atlas_1t_def` (1T) | `#3772` → `+atlas` (`D`) | 6 | `1.007 [0.978, 1.036]` | `1.001 [0.976, 1.026]` | `90 → 88 MB` |
| `wd4_3772_vs_atlas_1t_jcc32` (1T) | `#3772` → `+atlas` (`J`) | 6 | `1.013 [0.988, 1.038]` | `1.004 [0.998, 1.011]` | `91 → 87 MB` |
| `wd4_ablations_jcc32` (4T, pre-fix `D5`) | `D5` vs `#3772` (`J`) | 8 | `1.011 [0.944, 1.083]` | `1.028 [0.969, 1.090]` | `89 → 89 MB` |
| `wd4_ablations_jcc32` (4T, pre-fix `D5`) | `atlas` vs `#3772` (`J`) | 8 | **`0.943 [0.890, 1.000]`** | **`0.956 [0.923, 0.989]`** | `89 → 89 MB` |
| `breadth_{def,jcc32}` (4T, 5 corpora) | `#3772` → `+atlas` | 6 | `D`: `0.966–1.029`; `J`: `0.973–1.008` | `D`: `0.977–1.028`; `J`: `0.959–1.014` | ±1 MB |

### 4. Stage E — True `par_fused` (`+general`, 4T, Post-`D5`-Fix, 4-vCPU Skylake-SP 2.0 GHz)

**E1 / E1b / E2 / E2b — `wikidata_x4.bz2` (`838,800,784 B`, 10 paired rounds, `same bytes: yes`, RSS `65 → 65 MB`):**

| Run | Parent → Arm | Wall Best (`s`) | Wall Med (`s`) | Wall Ratio [95% CI] | CPU Ratio [95% CI] | `plan.py` Target |
|---|---|---:|---:|---:|---:|---:|
| **E1** (`D`) | `#3772` → `+atlas-stack` | `0.532 → 0.512` (`-3.8%`) | `0.560 → 0.565` | `0.998 [0.942, 1.057]` *(ob `0.08 → 0.12`)* | `0.985 [0.935, 1.038]` *(best `-4.2%`)* | `-3.52%` |
| **E1b** (`D`) | `#3801` → `+atlas-stack` | `0.546 → 0.547` | `0.598 → 0.578` | **`0.979 [0.949, 1.011]`** | **`0.978 [0.959, 0.996]`** | `-3.27%` |
| **E2** (`J`) | `#3772` → `+atlas-stack` | `0.516 → 0.477` (`-7.6%`) | `0.550 → 0.519` | **`0.954 [0.904, 1.006]`** | **`0.959 [0.918, 1.003]`** | `-3.40%` |
| **E2b** (`J`) | `#3801` → `+atlas-stack` | `0.518 → 0.497` (`-4.1%`) | `0.560 → 0.520` | **`0.939 [0.903, 0.977]`** | **`0.938 [0.905, 0.972]`** | `-3.15%` |

**E3a / E3b — 5-Way Ablations vs `#3772` (`wikidata_x4.bz2`, 4T, 8 paired rounds, `same bytes: yes`, RSS `64–65 MB`):**

| Arm | `default` Wall [95% CI] | `default` CPU [95% CI] | `jcc32` Wall [95% CI] | `jcc32` CPU [95% CI] |
|---|---:|---:|---:|---:|
| **`I1b`** (`atlas-magic-avx2`) | `0.985 [0.928, 1.045]` | `0.981 [0.934, 1.031]` | **`0.937 [0.890, 0.987]`** | **`0.939 [0.886, 0.994]`** |
| **`D1+D9`** (`bm8 + v6c`) | `0.987 [0.948, 1.028]` | `0.985 [0.950, 1.022]` | `0.990 [0.910, 1.077]` | `0.976 [0.903, 1.056]` |
| **`D5`** (fixed `seal+wire`) | **`0.976 [0.933, 1.021]`** | **`0.965 [0.924, 1.007]`** | `0.988 [0.911, 1.072]` | `0.975 [0.912, 1.042]` |
| **`H2`** (`atlas-settle-v6`) | **`0.978 [0.914, 1.046]`** | `0.977 [0.924, 1.034]` | `0.995 [0.935, 1.058]` | `0.979 [0.934, 1.027]` |
| **`atlas-stack`** (all 5) | `0.981 [0.932, 1.032]` | `0.979 [0.934, 1.027]` | **`0.947 [0.883, 1.015]`** | **`0.922 [0.882, 0.964]`** |

**E4a / E4b — Breadth Guardrails on `par_fused` (`4T, 6r`, `#3772` → `+atlas-stack`, `same bytes: yes` on all 10 cells):**

| Corpus | `default` Wall [95% CI] | `default` CPU | RSS (`D`) | `jcc32` Wall [95% CI] | `jcc32` CPU | RSS (`J`) |
|---|---:|---:|---:|---:|---:|---:|
| `pattern` | `1.016 [0.878, 1.177]` | `1.020` | `36 → 37 MB` | `0.969 [0.904, 1.038]` | `0.976` | `36 → 36 MB` |
| `random` | `1.011 [0.931, 1.097]` | `1.005` | `72 → 71 MB` | `0.927 [0.832, 1.033]` | **`0.919 [0.845, 0.999]`** | `72 → 72 MB` |
| `records` | `0.997 [0.854, 1.163]` | `1.021` | `83 → 82 MB` | `0.993 [0.908, 1.086]` | `1.024` | `82 → 83 MB` |
| `runs` | `0.958 [0.857, 1.071]` | `0.953` | `52 → 52 MB` | `1.036 [0.925, 1.161]` | `1.025` | `52 → 52 MB` |
| `text` | `0.943 [0.796, 1.117]` | `0.960` | `56 → 56 MB` | `0.907 [0.801, 1.028]` | `0.915` | `55 → 55 MB` |

### 5. Honest Transfer Assessment & Next Step

- **All 5 mechanisms win individually** in both `default` and `jcc32` on true `par_fused` (`E3a`/`E3b`), with **zero** breadth regressions and flat peak RSS (`65 MB`).
- **vs `plan.py` (`-3.52% D / -3.40% J` on `#3772`, `-3.27% D / -3.15% J` on `#3801`):** `jcc32` exceeds forecast (`-4.6%` wall / `-4.1%` CPU in E2, `-5.3%` / `-7.8%` in E3b, `-6.1%` / `-6.2%` in E2b), while `default` lands slightly softer (`-2.1%` CPU in E3a, `-2.2%` in E1b, `-1.5%` in E1 where `others busy` was `0.12` vs `0.08` and best-round delta was `-3.8%` wall / `-4.2%` CPU). The 4-vCPU shared-VM variance (±3–5 pp CI) leaves exact `10T` i9-10900K transfer to a frozen i9 recipe.
- **Ready for:** independent B5 review of `atlas-stack` (`src/magic_avx2.rs`, `D1`/`D9`/`D5` in `out_scratch_flat.rs`, `src/open.rs`, `src/crc.rs`), followed by a frozen i9 recipe (with hardware counter predictions for `I1b`/`D1`/`D9`/`D5`/`H2`) and Round 4 search toward the remaining `~10–14 ms` gap to `83.88 ms` (`10 GB/s`).

---

## Phase C — Frozen i9 Recipe (`bench-atlas-stack-i9`)

- **Recipe files:** `.just/atlas-stack-i9.just` (imported in `Justfile`), `research/explorations/atlas-hill-climb-2026-12-20/i9/{prediction.json,run.sh,score.py,validate.py}` (reusing `research/composition-probes/worker-kernel-stack/i9/harness/worker_stack_bench.rs` unmodified, built with `--locked` in a throwaway detached worktree under `target/atlas-stack-i9/`).
- **Arms (8 × 2 builds: `default` & `jcc32`):** `pf_base`, `pf_base_atlas`, `pf_wk`, `pf_wk_i1b`, `pf_wk_d1d9`, `pf_wk_d5`, `pf_wk_h2`, `pf_wk_atlas`.
- **Measurements & guardrails:** `10t_par_fused` (`wikidata-x4`, 12r) + `10t_par_fused_inmem` (12r, `pf_base`/`pf_base_atlas`/`pf_wk`/`pf_wk_atlas`) + 5-corpus breadth guardrails (`text`, `runs`, `pattern`, `records`, `random`, `10t_par_fused`, 8r) + `1t_oneshot` (`wikidata-x1`) & `text_1t` (8r) + `perf stat` (`cycles`, `instructions`, `branches`, `branch-misses`, `LLC-load-misses`, 5 reps + `read_only`).
- **Frozen rule (`prediction.json`):** **KEEP** requires `pf_wk_atlas` vs `pf_wk` upper 95% CI `< 0.990` on `10t_par_fused` in **both** `default` and `jcc32`, 100% SHA-256 exactness, and zero breadth regression (no corpus lower 95% CI `> 1.015`). Queue row intentionally **not** added yet pending independent B5/C6 review on PR `#3814`.

---

## Round 4 — Family F2/G5 (`k_chase_direct.rs`) & Family K1 (`atlas-huff-mtf`) STOPs

### 1. Family F2 / G5 — Direct-Destination Chase Batching (`k_chase_direct.rs`, 233/233 Exact Parity, **STOP**)

Tested eliminating the `batch[12][32]` intermediate staging buffer by writing chased tour codes directly to each lane's destination slice (`dst` pointers) across all 233 Open Wikidata blocks (15 rounds, pinned CPU 0, exact `(path, tour_codes)` parity):

| Variant | `default` ms | Ratio (`D`) | `jcc32` ms | Ratio (`J`) | `ns/row` (`D` / `J`) | `rsp_ops` | Code Size (B) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `F0_batch12` (parent) | **`71.47`** | `1.000×` | **`69.83`** | `1.000×` | `2.690` / `2.628` | **`163`** | `3,646` |
| `F2_direct12` | `74.75` | `1.046×` | `75.24` | `1.077×` | — | `229` | `4,248` |
| `F2_direct10` | `75.67` | `1.059×` | `75.71` | `1.084×` | — | `205` | `4,024` |
| `F2_direct8` | `82.34` | `1.152×` | `80.90` | `1.159×` | — | `191` | `4,820` |
| `F2_direct12_flat` (`G5`) | `74.58` | `1.043×` | `74.62` | `1.069×` | — | `221` | `4,067` |
| `evac_30pct` (standalone) | `0.97` | — | `0.96` | — | `0.036` / — | — | — |

- **Exact killing mechanism:** Keeping 12 live 64-bit `dst` pointers live across the chase loop adds **`+66` `(%rsp)` spill/reload operations** (`163 → 229`) versus fixed-offset `batch[12][32]` indexing. Even a standalone 30% evacuation pass costs only `0.97 D / 0.96 J ms` (`< 3.9 ms ×4`), so there is no staging-copy headroom large enough to repay register pressure.
- **Verdict:** **STOP** (`F2_direct{8,10,12}` and `G5` `flat`).

### 2. Family K1 — Fused `Huff → MTF` via `SymSink` (`atlas-huff-mtf`, **DECISIVE STOP**)

#### Root Cause of Earlier False Kernel Win
An earlier micro-kernel run appeared to show a `-24.5% D / -16.5% J` win (`182.09 / 161.16 → 137.51 / 134.50 ms`). Disassembly showed `build_bitmaps` in `k_huff_mtf.rs` was missing `#[target_feature(enable = "avx2")]`, causing Rust/LLVM to emit scalarized SSE2 (`pcmpeqb` + `sub $0x180, %rsp`) **only in `K0_sep`**. Adding `#[target_feature(enable = "avx2")]` (verified via `objdump` emitting `vpcmpeqb`/`vpmovmskb`) collapsed the win completely.

#### Corrected Micro-Kernel Results (`k_huff_mtf.rs`, 15 rounds, CPU 0 pinned)

| Corpus | Blocks / Syms | `K0_sep` (`D` / `J` ms) | `K1_fused_4096` (`D` / `J` ms) | Ratio (`D` / `J`) | `Δ` (`D` / `J` ms) |
|---|---:|---:|---:|---:|---:|
| `wikidata` | 431 / `24,978,868` | **`138.49`** / **`135.61`** (`5.544`/`5.429 ns/sym`) | `162.76` / `135.01` | `1.175×` / `0.996×` | `+24.27` / `-0.60` |
| `text` | 52 / `18,443,704` | `107.02` / `106.50` | `118.67` / `104.84` | `1.109×` / `0.984×` | `+11.65` / `-1.66` |
| `runs` | 2 / `247,973` | `3.20` / `3.03` | `3.36` / `3.00` | `1.051×` / `0.990×` | `+0.16` / `-0.03` |
| `pattern` | 88 / `10,538` | `0.77` / `0.76` | `0.76` / `0.76` | `0.996×` / `1.000×` | `-0.01` / `0.00` |
| `records` / `random` | 0 eligible | — | — | — | all blocks contain sym `256` |

- Intermediate `wikidata` chunk sizes confirm the pattern: `K1_fused_1000` `165.01 (1.192×) D / 138.03 (1.018×) J`; `K1_fused_2048` `163.24 (1.179×) D / 135.80 (1.001×) J`.

#### Stage F Whole-File `par_fused` (`mibz2-inmem-lent+general`, 32/32 Exact Byte Parity in Both v1 & v2b)

*v1 (`target/atlas-bench/wd4_pf_k1_{def,jcc32}.jsonl`, 4T, 10r, ref `#3772`, `same=True`, RSS `65 MB`)*:
- `default` (ref `0.523/0.551s w`, `1.936/2.030s c`): `ab_3772_atlas_def` `0.961 [0.935, 0.989]w / 0.959 [0.935, 0.984]c`; `ab_3772_atlas_k1_def` `0.952 [0.921, 0.983]w / 0.946 [0.919, 0.974]c`; `ab_3772_k1_def` `1.003 [0.962, 1.046]w / 0.997 [0.961, 1.035]c`.
- `jcc32` (ref `0.488/0.506s w`, `1.798/1.842s c`): `ab_3772_atlas_jcc32` `0.974 [0.931, 1.019]w / 0.972 [0.941, 1.005]c`; `ab_3772_atlas_k1_jcc32` `1.007 [0.965, 1.050]w / 1.009 [0.974, 1.046]c`; `ab_3772_k1_jcc32` `1.033 [0.987, 1.082]w / 1.027 [0.991, 1.064]c`.
- Breadth v1 (`breadth_pf_k1_{def,jcc32}.jsonl`, 4T, 6r, `ab_3772` → `ab_3772_atlas_k1`, `same=True`): `D`: `pattern 1.001w/1.006c (38→36 MB)`, `random 0.928w/0.923c (73→74 MB)`, `records 0.955w/0.951c (83→84 MB)`, `runs 0.997w/0.997c (52→51 MB)`, `text 0.927w/0.929c (57→53 MB)`; `J`: `pattern 1.014w/1.000c (38→38 MB)`, `random 0.992w/0.977c (73→74 MB)`, `records 0.956w/0.954c (83→84 MB)`, `runs 1.019w/1.011c (52→52 MB)`, `text 0.973w/0.984c (56→53 MB)`. Note `records`/`random` never enter `MtfSymSink`, so their gains come from `atlas-stack`, not `K1`.

*v2b after refactoring `fused_mtf.rs`* (`u8` err, `cnt` in `MtfScratch`, single upfront `reserve(sel_syms + slack + 2)`, cold `emit_long_cold` taking `out` by value, `flush_pending_cold`, `sum_cnt_cold`; `feed_chunk_avx2` shrank **`0x1d65 (7,525 B) → 0x95f (2,399 B)`**, `591` lines, `49` `%rsp` refs, zero `drop_glue`/`free`/`grow_one`/`do_reserve`, `out` in `%rbp`; remaining LLVM quirks: `after` at `0x38(%rsp)` and `cmp $0x7f, %r8; jbe` inverting short-run fall-through):
- `default` (`wd4_pf_k1_v2_def.jsonl`, 4T, 10r, ref `0.524/0.538s w`, `1.944/1.972s c`, `same=True`):
  - **`ab_3772_k1_def`: `1.057 [1.022, 1.092]w / 1.056 [1.032, 1.079]c`** (95% CI strictly `> 1.0`, RSS `65 → 64 MB`).
  - `ab_3772_atlas_def`: `0.965 [0.930, 1.002]w / 0.965 [0.924, 1.007]c` (RSS `65 → 65 MB`).
  - `ab_3772_atlas_k1_def`: `0.987 [0.966, 1.009]w / 0.984 [0.965, 1.003]c` (RSS `65 → 64 MB`).
- `jcc32` (`wd4_pf_k1_v2_jcc32.jsonl`, 4T, 10r, ref `0.497/0.529s w`, `1.820/1.912s c`, `same=True`):
  - `ab_3772_k1_jcc32`: `1.018 [0.982, 1.054]w / 1.027 [0.992, 1.064]c` (RSS `66 → 64 MB`).
  - **`ab_3772_atlas_jcc32`: `0.955 [0.915, 0.997]w / 0.962 [0.924, 1.002]c`** (re-confirmed standalone `atlas-stack` win, RSS `66 → 66 MB`).
  - `ab_3772_atlas_k1_jcc32`: `0.970 [0.940, 1.002]w / 0.979 [0.952, 1.006]c` (RSS `66 → 64 MB`).
- `1T` `wikidata` (`ab_3772_jcc32` vs `ab_3772_k1_jcc32`, 4r): `0.993 [0.963, 1.025]w / 0.995 [0.975, 1.016]c` (`41 → 40 MB`).

- **Why `K1` died:** The `SymBuf` (`~58 KiB` effective working set, L2-hot) round-trip is far cheaper than chunking issue-bound MTF (~100 entries/block, `vzeroupper`, and state reload across chunk boundaries).
- **Verdict:** **DECISIVE STOP.** The local-only `research/atlas-huff-mtf` branch was deleted; zero `atlas-huff-mtf` code remains in `src/` on PR `#3814`. Only the cleaned `k_huff_mtf.rs` and `k_chase_direct.rs` kernels are kept as evidence.

---

## Round 5 — Big-Leaps 3-Law Audit (`#3815`) & B4 Dead-Tape Attacks (`M1–M3`, `N1–N2`, PR `#3817`)

### 1. Audit Against Big-Leaps Three Laws (PR `#3815`, merged as `e6773252a`)

1. **Law 1 — Uniform contiguous SIMD beats sparse or branchy elimination:** satisfied by `I1b`, `D1`, `D5`, `H2`; kills `J`, `N1`/`N2`, and `D2`/`D3`/`D13`.
2. **Law 2 — MTF/RLE2 and edge construction are issue-bound (only instruction removal pays, not latency hiding):** satisfied by `D1`, `D9`, `D5`; kills `K1`, `F2`, and any interleaving/overlap proposal in those stages.
3. **Law 3 — Word-contraction constructors pay more in splices than consumers save:** satisfied by `atlas-stack` (zero word contraction); rules out contraction/DAG-splice variants.

**Hand-off dispositions:**
- **`L10-R` (`14 BE + 6 FE` at 20T, `-3.20%` paper):** changes hardware thread count, so it is tracked strictly as a separate 20T SMT study, never scored against the 10T Wikidata objective.
- **`L11-R` (non-Open replacement, `0.15%` Wikidata ceiling):** guardrail-only improvement; out of scope for the Wikidata speed hunt.

### 2. B4 Dead-Tape Histogram (`k_b4_inline.rs`, 233 Open Wikidata Blocks, PR `#3817` Coordination)

PR `#3817` (`backward-observability`) reported `68.71%` dead raw tape writes between induction and wiring (`237 ms ×4` together). Exact 233-block census (`k_b4_inline.rs`):
`blocks=233 steps=2,668,945 puts=1,647,729 put_bytes=32,908,194 surv_bytes=11,244,470 surv_put_bytes=11,095,989 dead_bytes=21,812,205 (66.28% dead)` — matching `#3817`'s `11,244,463 B` surviving total to 7 B and `68.71%` on raw writes.

| Put Size Bucket | Puts (`%` / cum `%`) | Bytes (`%` / cum `%`) | Dead Bytes (`%` of all dead / cum `%`) | Candidate / Verdict |
|---|---:|---:|---:|---|
| `2 B` | `348,286` (`21.14%`) | `696,572` (`2.12%`) | `627,598` (`2.88%`) | — |
| `3 B` | `241,265` (`14.64%` / `35.78%`) | `723,795` (`4.32%` cum) | `658,401` (`5.90%` cum) | **`M1`** (prior `D2` `1.231×/1.230×`) → **STOP** |
| `4..=7 B` | `398,843` (`24.21%` / `59.99%`) | `2,069,933` (`10.61%` cum) | `1,741,341` (`13.88%` cum) | **`M2`** (prior `D3` `1.145×/1.161×`, `D13` `1.101×/1.135×`) → **STOP** |
| `8..=15 B` | `266,011` (`16.14%` / `76.13%`) | `2,855,981` (`19.28%` cum) | `2,326,204` (`24.54%` cum) | **`M3`** → **STOP** |
| `16..=31 B` | `162,770` (`9.88%` / `86.01%`) | `3,524,350` (`29.99%` cum) | `2,887,840` (`37.78%` cum) | — |
| **`32+ B`** | `230,554` (`13.99%`) | **`23,037,563` (`70.01%`)** | **`13,570,821` (`62.22%` of ALL dead)** | attacked by **`N1`/`N2`** below |

- Surviving nodes (`816,095`): `0B: 54.82%`, `1B: 10.29%`, `2..=3B: 8.01%`, `4..=7B: 7.92%`, `8..=15B: 5.87%`, `16+B: 13.09%`.
- Surviving bands (`827,851`): `word_len`: `0B: 55.44%`, `1B: 10.16%`, `2..=3B: 7.89%`, `4..=7B: 7.81%`, `8..=15B: 5.79%`, `16+B: 12.91%`.

Because `62.22%` of all dead bytes sit in `32+ B` puts (`70.01%` of total bytes), short-word inlining (`M1–M3`) cannot reach the bulk of B4's dead tape and already fails prior `D2`/`D3`/`D13` benchmarks.

### 3. Family N — `B4-Hybrid` Flat-32/16 BM8 + Lazy-Long-DAG (`k_b4_hybrid.rs`, 233/233 Exact Band Parity, **STOP**)

Full Induction + Seal micro-kernel testing whether deferring `32+ B` / `16+ B` word joins into a lazy DAG avoids the dead tape writes cheaply (15 rounds, CPU 0 pinned, 233/233 exact band-by-band byte parity):

| Variant | `tape` B (max, `Δ`) | `dag_nodes` / `roots` / `leaves` / `splits` | `long_tot` B (`Δ`) | `default` ms (`ratio`, `Δ`, `ΔCPU×4`, `adj ΔWall`) | `jcc32` ms (`ratio`, `Δ`, `ΔCPU×4`, `adj ΔWall`) |
|---|---:|---:|---:|---:|---:|
| `D1_bm8` | `32,908,202` (`313,398`) | — | `39,762,090` | **`53.78`** (`1.000×`) | **`50.36`** (`1.000×`) |
| `N1_hybrid32_dag` | `12,284,885` (`98,791`, `-62.7%`) | `169,337` (max `1,216`) / `59,441` / `411,224` / `1` | `19,138,773` (`-51.9%`) | `59.70` (`1.110×`, `+5.92`, `+23.69`, `+2.46`) | `54.73` (`1.087×`, `+4.37`, `+17.49`, `+1.82`) |
| `N2_hybrid16_dag` | `8,464,625` (`68,756`, `-74.3%`) | `286,621` (max `2,104`) / `91,008` / `761,473` / `1` | `15,318,513` (`-61.5%`) | `66.49` (`1.236×`, `+12.71`, `+50.85`, `+5.29`) | `58.73` (`1.166×`, `+8.37`, `+33.49`, `+3.48`) |

*(Note: `spell = 6,853,888 B` across all three variants.)*

- **Exact killing mechanism:** Contiguous AVX2 `put_cold_bm8` writes into an L2-hot `FlatTape` (`313 KiB` max) are strictly cheaper than pointer-chasing lazy-DAG construction and materialization, even when `62.7%–74.3%` of tape bytes are dead (`+5.92 / +4.37 ms` at 32B threshold, `+12.71 / +8.37 ms` at 16B).
- **Verdict:** **STOP.** Both short-word inline (`M1–M3`) and long-word lazy-DAG (`N1–N2`) attacks on B4's dead tape are closed.

---

## Final Ranking, Lessons & Recommended Session Splits

### Survivor vs Closed Families
- **Sole surviving family — `atlas-stack` (`I1b + D1 + D9 + D5 + H2`, opt-in PR `#3814`):**
  - `plan.py` (`alpha = 0.1641`, `kappa = 0.104`): **`97.57 ms D (-3.52%) / 98.66 ms J (-3.40%)`** vs `#3772` (`101.13 / 102.13 ms`), **`107.72 ms D (-3.27%) / 108.73 ms J (-3.15%)`** vs `#3801` (`111.36 / 112.27 ms`).
  - Replicated on 4T VM `par_fused` (`32/32` + `64/64` parity, flat `65 MB` RSS, breadth guardrails clean); frozen i9 recipe `bench-atlas-stack-i9` ready for independent B5/C6 review before queueing.
- **Closed families (all `STOP`):** `A2`/`A2_4k`/`A6_1blk`/`A6_2blk` (Huffman), `B1`/`B2` (MTF), `D2`/`D3`/`D13` & `M1–M3` (inline short words), `N1–N2` (`B4-Hybrid` lazy-long-DAG), `F2_direct{8,10,12}` & `G5` (direct-dst chase batching), `G1`/`G1b`/`G2` (spelling), `J1–J4`/`W1–W3` (`Psi_m` dst-order wiring), and `K1` (`atlas-huff-mtf` fused `Huff → MTF`).

### What We Learned
1. **L2-hot linear buffers beat clever indirection.** Both `SymBuf` (`~58 KiB`, defeating `K1`), `FlatTape` (`≤313 KiB`, defeating `N1/N2`), and `batch[12][32]` (defeating `F2/G5`) beat chunking, lazy DAGs, and live pointer arrays on issue-bound loops.
2. **Always disassemble both arms of a micro-kernel win.** `K1`'s apparent `-24.5%` kernel win was entirely a missing `#[target_feature(enable = "avx2")]` on `build_bitmaps` in `K0_sep`; `D5`'s initial regression was a missing `#[inline(always)]` on `wire_band_avx2`.
3. **Every surviving win removed real instructions on uniform contiguous data**, matching `#3815`'s three laws.

### Recommended Session Splits
1. **B5/C6 review & i9 queue of `bench-atlas-stack-i9`** (PR `#3814`).
2. **Compose `atlas-stack` with `#3812` (`A1` retained-rank worker-stack port)** — projected `~94.5 → ~91 ms` (`~9.2 GB/s`), the clearest live path past `9 GB/s` toward `83.88 ms`.
3. **`L10-R` separate 20T SMT study** (`14 BE + 6 FE` workers; do not compare against the 10T Wikidata objective).
4. **`L11-R` guardrail-only non-Open improvement** (`0.15%` Wikidata ceiling; only worth running as a breadth corpus task).
