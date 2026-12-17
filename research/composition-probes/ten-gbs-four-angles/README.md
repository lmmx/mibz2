# 10 GB/s Breakthrough Research: Four-Angle Ceiling & Prototype Study

- **Investigation:** `decoder-composition--ten-gbs-four-angles`
- **Base commit:** `f49c30fa` (0.5.33 Qbase candidate merged at `c85b6d2c` / `#3612`)
- **Hardware:** 4-vCPU KVM guest (2 physical cores × 2 SMT), Intel Xeon Haswell-EP @ 2.30 GHz, 32 KiB L1d / 256 KiB L2 per core, 45 MiB L3, AVX2 + BMI1 + BMI2 + PCLMULQDQ, `rustc 1.99.1`.
- **Corpus:** Canonical `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), repeated ×4 (`838,800,784` output bytes, 1,724 blocks, 932 Open deferred-tour blocks).
- **Contract:** Whole-output `placed::contiguous::budget::attempt_budget` (exact path of `decode_parallel` on the target cell), fresh `demand_zero::try_zeroed` output per round, plus prefaulted `try_decode_into` diagnostic arms separating kernel page zeroing from pure decoder compute. Every non-floor arm was verified 100% byte-for-byte against `mibz2::decode_parallel` before timing.
- **No `src/` changes and no CPU-specific gates.** All staged experiments ran in isolated `/tmp` clones driven by reproducible staging scripts in this directory.

## Executive Verdict

**None of the four angles produced a `>= 10%` whole-decoder CPU reduction on the VM.** Each angle was carried through its frozen `>= 15%` whole-decoder oracle ceiling gate and (where cleared) through byte-exact prototypes plus changed mechanisms, yielding a closed, measured reason why each angle cannot reach its ceiling on the fresh-output `&[u8] -> Vec<u8>` contract:

| Angle | Best Oracle Ceiling (Fresh W=4 / W=1) | Gate (`>=15%`) | Prototypes & Changed Mechanisms Tested (100% Byte-Exact) | Best Measured Whole-Decoder Result (Fresh W=4 / PF W=4) | Verdict & Killing Cost |
|---|---:|---:|---|---:|---|
| **1. Intermediate-free construction** | **-38.36% / -37.09%** (`O1_FREE_ALL_OPEN`)<br>**-23.99% / -24.00%** (`O1B_FREE_CONSTRUCT`) | **PASS** | M1 zero-`OutQ16` bwd-`LF`, M2 fused MTF, M3 zero-elim `Tile8`+`u128` trace; changed mechanism V2: `StreamOpenSink` (`Huff->MTF->OutQ16`) + `InRegElim` (`Node16`+`u128`) | `-0.93%` / `+0.74%` (`V2_M2`)<br>`-3.20%` / `-1.39%` (`V2_M4` stacked w/ fast spell) | **STOP:** Bwd-`LF` loses `F`-order (`+535 ms` tape RLE1, `+144 ms` per-run wire); trace does 4.5× more steps (`769 ms` vs `463 ms`); 1 KiB chunk streaming thrashes 32 KiB L1d (`+55 ms`); `u128` in-reg elim saves only `52.5 ms` (`-1.9%`) because `ind_elim` is L2 pointer-chase bound. |
| **2. Fast consumers (grammar-cut & pair doubling)** | **-4.18% / -6.31%** (free chase)<br>**-5.28% Q1 / -5.61% Q2** (L2-warm matched speller) | **FAIL (`<15%`)** | Zero-cost oracle L2-warm per-block `chase + emit` on all 233 Open blocks (×4 = 932), matched code-agnostic fast speller | Ceiling `-5.28%` Q1 / `-5.61%` Q2 (`-6.97%` / `-7.39%` PF) | **STOP AT CEILING:** Grammar-cut saves `<= 0.85%` on multi-block ×4 and free chase caps at `-4.2%..-6.3%`. Pair doubling explodes dict size (`26.7 -> 92.9 -> 461.8 KiB`), spilling L1d (Q1) and L2 (Q2, where `emit` regresses). |
| **3. Write once (NT stores + register CRC)** | **-15.07% / -14.30%** (ord floor)<br>**-11.79% / -12.17%** (NT floor) | **BORDERLINE / NT FAILS** | `A3_1` L1d staging + reg-CRC + `_mm256_stream_si256`; changed #1 `A3_2` ord-store reg-CRC; changed #2 `A3_3` zero-staging hoisted direct speller | `A3_1` `+1.65%` / `+5.55%`<br>`A3_2` `-2.28%` / `+3.20%`<br>`A3_3` `-3.60%` / `+0.81%` | **STOP (small win in notes only):** Kernel `clear_page_erms` leaves fresh 4 KiB pages hot in L1/L2, so NT stores pay cache invalidation + WC serialization (`+91..+115 ms` slower than ordinary stores); L1d staging costs `+39..+51 ms`, exceeding `~2.5%` CRC re-read saving. |
| **4. Open challenger** | **39.6%** (`LIMIT=0` full contraction)<br>**46.6%** (zero-intermediate streaming) | **PASS** | Challenger 4A: `LIMIT=0` full-contraction SLP (`m=1`, zero `OutQ`/`edges`/`chase`/`tape`) + `LIMIT in {1..64}` spectrum; Challenger 4B: zero-intermediate streaming (`V2_M1..M4`); Challenger 4C: RLE FM-index | 4A (`LIMIT=0`): **`5,280 ms`** construct-only (**4.7× slower**)<br>4A (`LIMIT=32`): `-2.3%`<br>4B (`V2_M4`): `-3.2%` | **STOP:** Full contraction explodes strips 16.4× (`52,990/blk`) and elim steps 8.5× (`97,534/blk`, `4,168 ms` elim). Sweeping `LIMIT` 1..64 reveals a conservation law (elim vs chase+emit trade ~1:1). RLE FM-index is bounded below by `A1_M3`'s `15.9 ns/step` (`>= 1,690 ms`). |

---

## 0. Complete VM Stage-by-Stage Baseline Ledger (`BASE` = 0.5.33 Qbase)

Instrumented with `CLOCK_THREAD_CPUTIME_ID` (`stage_base_prof.py`, [base-profile.txt](base-profile.txt)) and paired against fresh vs prefaulted `getrusage` ([ceilings-w4.txt](ceilings-w4.txt), [ceilings-w1.txt](ceilings-w1.txt)):

- **Corpus structure (Wikidata ×4):** `1,724` total blocks (`932` Open full 900 KB blocks accounting for ~99.99% of bytes + `792` tiny tail blocks), `99.92M` Huffman symbols, `65.31M` MTF run records, `106.27M` retained thin rows (`m/blk = 114,024`), `3.02M` thick strips (`ns/blk = 3,240`), `10.68M` elimination steps (`11,455/blk`), `3.31M` bands (`3,553/blk`), `1.54M` dictionary codes (`1,656/blk`).

| Stage | Prefault W=1 (`ms`) | Share of Pure Compute (`2,114 ms`) | Share of Fresh W=4 (`2,775 ms`) | Measured Unit Cost |
|---|---:|---:|---:|---|
| Kernel fresh-page zeroing + minor faults (`204.8k` faults) | — (`~615` fresh) | — | **22.1%** | `~3.0 µs / 4 KiB page` (KVM nested paging + zeroing) |
| `candidates` (parallel block-magic search) | 45.0 | 2.1% | 1.6% | — |
| `huff` (`read_item_compact_with_scratch`) | 279.5 | 13.2% | 10.1% | `2.80 ns / sym` (~6.4 cyc/sym) |
| `front_mtf` (AVX2 MTF + RLE2 -> `Runs`) | 287.4 | 13.6% | 10.4% | `4.40 ns / run` (~10.1 cyc/run) |
| `pass1_outq` (`Slot8` AVX2 `OutQ16` + strips) | 235.5 | 11.1% | 8.5% | `3.61 ns / run` (~8.3 cyc/run) |
| `ind_nodes` (build `Narrow` node lists) | 94.1 | 4.5% | 3.4% | `31.2 ns / strip` |
| `ind_elim` (`FlatSliceElim` 10.68M steps) | 268.3 | 12.7% | 9.7% | `25.1 ns / step` (~58 cyc/step) |
| `ind_seal` (`assign_bottom` + `inline16` + `rle_meta`) | 100.3 | 4.7% | 3.6% | `30.3 ns / band` |
| `wire_fwd` (`OutQ16` -> `edges[0..m]`) | 111.4 | 5.3% | 4.0% | `1.05 ns / edge` (~2.4 cyc/edge) |
| `chase` (8-lane `chase_pages` -> `u16` tape) | 204.0 | 9.7% | 7.4% | `1.92 ns / visit` (~4.4 cyc/visit) |
| `interval_rle` (`edited_length`) | 25.4 | 1.2% | 0.9% | `O(bands)` |
| `emit_crc` (user: `Program::emit` + 16 KiB tile CRC) | 462.6 | 21.9% | 16.7% | `0.55 ns / byte` (~1.27 cyc/B) |
| **Pure compute sum** | **2,113.6** | **100.0%** | **77.9%** | — |

**Key structural fact:** No single computational stage exceeds **16.7%** of total fresh-output CPU (or **21.9%** of pure compute). Work is evenly distributed across seven L2-resident stages, while kernel page zeroing adds a 22.1% floor on the VM (`~18–20%` in prior VM ledgers).

---

## 1. Phase 1: Whole-Decoder Oracle Ceiling Screen

Script: [stage_ceilings.py](stage_ceilings.py) | Raw outputs: [ceilings-w4.txt](ceilings-w4.txt) (W=4, 5 interleaved rounds), [ceilings-w1.txt](ceilings-w1.txt) (W=1, 3 interleaved rounds).

| Arm | W=4 `api_ms` | W=4 `cpu_ms` | W=4 `dCPU%` | W=1 `cpu_ms` | W=1 `dCPU%` | Gate (`>= 15%`) |
|---|---:|---:|---:|---:|---:|---|
| `BASE` (fresh `attempt_budget`) | 729.4 | 2775.4 | +0.00% | 2645.3 | +0.00% | baseline |
| `O1_FREE_ALL_OPEN` (free Program+tape after MTF) | 431.4 | 1710.9 | **-38.36%** | 1664.1 | **-37.09%** | **PASS** |
| `O1B_FREE_CONSTRUCT_ONLY` (free edges+dict, real chase+emit) | 531.6 | 2109.7 | **-23.99%** | 2010.4 | **-24.00%** | **PASS** (~-30% L2-warm) |
| `O2A_FREE_CHASE_ONLY` (skip `chase_pages`) | 686.5 | 2659.4 | **-4.18%** | 2478.4 | **-6.31%** | **FAIL (`<15%`)** |
| `O3A_WRITE_FLOOR_ORD` (zero spell/CRC, ord `memcpy`, floor-only) | 593.8 | 2357.1 | **-15.07%** | 2266.9 | **-14.30%** | **BORDERLINE** |
| `O3B_WRITE_FLOOR_NT` (zero spell/CRC, `_mm256_stream_si256`, floor-only) | 617.4 | 2448.1 | **-11.79%** | 2323.5 | **-12.17%** | **FAIL (`<15%`, +91 ms vs ord)** |
| `O3C_PREFAULT_BASE` (`try_decode_into` diagnostic) | 544.3 | 2160.9 | +0.00% | 2101.3 | +0.00% | pf baseline (-22.1% vs fresh) |
| `O3D_PREFAULT_ORD` (pf zero spell/CRC, ord `memcpy`) | 457.6 | 1811.6 | -16.17% | 1750.9 | -16.68% | pf diagnostic |
| `O3E_PREFAULT_NT` (pf zero spell/CRC, NT store) | 455.6 | 1803.0 | -16.56% | 1754.4 | -16.51% | pf diagnostic (-8.6 ms vs ord) |

*(Cold-DRAM `O2B`/`O2C` in Phase 1 had ~1.3 GB oracle replay overhead + shipped literal-fast-path bias; re-measured cleanly L2-warm with a matched code-agnostic fast speller in Section 3 below.)*

---

## 2. Angle 1: Construction That Never Builds the Intermediate

### Attempt 1 (v1): Eliminate `OutQ16`, `Pass 1`, and Node Elimination via Backward-`LF` & Direct Trace

Script: [stage_angle1.py](stage_angle1.py) | Raw outputs: [angle1-w4.txt](angle1-w4.txt), [angle1-w1.txt](angle1-w1.txt). All 8 arms passed 100% byte-exact verification on all `838,800,784` B (`accepted=932/932`, `trace_ok=932/932`, `trace_fb=0`).

- **`A1_M1_ZERO_OUTQ_LF`:** Eliminates `OutQ16` completely; builds backward-`LF` `edges_LF[0..m]` sequentially from `thin_runs` via a 4 KiB L1d `BandCur[256]`; runs unchanged 8-lane `chase_pages`; scans/edits RLE1 on the linear reverse tape; emits words forward.
- **`A1_M2_FUSED_MTF`:** `A1_M1` + fuses Pass 1 (`thin_runs`, thick `strips`, counts, `mark`) directly into `runs::front_fused_open_compact` (zero `Runs` `CAP=127` splits/merges, zero `records_injective`).
- **`A1_M3_ZERO_ELIM`:** `A1_M2` + eliminates node build, doubly-linked lists, Rauzy-Veech elimination, `FlatSlice`, and `assign_bottom`, replacing them with compact 8-byte `Tile8` + 64-row directory + `u128`-register direct trace.

| Arm (v1) | Fresh W=4 `cpu_ms` (`dCPU%`) | PF W=4 `cpu_ms` (`dCPU%`) | PF W=1 `cpu_ms` (`dCPU%`) | Stage Diagnostic (W=1, `ms`) |
|---|---:|---:|---:|---|
| `BASE` | 2906.2 (+0.00%) | 2221.0 (+0.00%) | 2089.0 (+0.00%) | `p1=236 ind=463 wir=111 chs=204 irle=25` |
| `A1_M1_ZERO_OUTQ_LF` | 3518.1 (**+21.06%**) | 3007.8 (**+35.42%**) | 2790.2 (**+33.57%**) | `p1=321 ind=428 wir=263 chs=210 tape_rle=561` |
| `A1_M2_FUSED_MTF` | 3609.2 (**+24.19%**) | 2952.4 (**+32.93%**) | 2786.9 (**+33.41%**) | `mtf+p1=555 ind=433 wir=266 chs=218 tape_rle=569` |
| `A1_M3_ZERO_ELIM` | 3855.3 (**+32.66%**) | 3281.7 (**+47.76%**) | 3149.8 (**+50.79%**) | `mtf+p1=554 trace=769 wir=268 chs=211 tape_rle=564` |

**Measured costs that killed v1:**
1. **Backward-`LF` breaks `interval_rle` (`+535 ms`):** Forward `edges_FL` keeps rows sorted by `F[r]`, enabling `O(bands)` binary-search quartet detection (`25 ms`). Backward `edges_LF` walks backward through `L` (unsorted by `r`), forcing a linear scan over all `106.3M` `u16` tape codes (`561 ms`).
2. **Per-run wiring beats losing `OutQ16` (`+144 ms`):** `wire_fwd` reads contiguous `OutQ16` chunks per band (avg span `32.1` edges -> `1.05 ns/edge`, `111 ms`). Wiring directly from `thin_runs` processes avg run width `1.6` edges (`20×` more loop iterations, random `BandCur[256]` access, overlapping 32B stores -> `263 ms`).
3. **Direct trace loses 1.66× to Rauzy-Veech elimination (`+341 ms`):** `A1_M3` executed **`48,290,452` tile-directory lookups** (`51,813` steps/block × `15.9 ns/step` = `769.1 ms`), whereas `FlatSliceElim` compressed strip chains into **`10,675,880` elimination steps** (`11,455` steps/block = `427.8 ms`, `4.5×` fewer steps).
4. **Inline MTF fusion spilled registers:** Embedding `emit_run!` inside the AVX2 MTF shuffle loop degraded `mtf + p1` to `555 ms` (no net win over separate `front_mtf` + `pass1_outq` = `523 ms`).

### Changed Mechanism (v2): Keep `OutQ16`/`wire_fwd`/`interval_rle`; Eliminate `SymBuf` + `Runs` + `FlatSlice`

Script: [stage_angle1_v2.py](stage_angle1_v2.py) | Raw outputs: [angle1-v2-w4.txt](angle1-v2-w4.txt), [angle1-v2-w1.txt](angle1-v2-w1.txt). All 10 arms passed 100% byte-exact verification (`stream_ok=932/932`, `inreg_ok=932/932`, `inreg_spills=1,573,296 / 10,675,880` = **85.3% pure in-register `u128` joins**).

- **`V2_M1_STREAM_FRONT`:** Implements `StreamOpenSink: SymSink` plugged directly into `block::decode_runs`, streaming L1d-hot 1 KiB Huffman chunks through stack `[u64; 18]` bitmaps -> AVX2 MTF -> L1d `batch[1044]` -> `Slot8` AVX2 `OutQ16` + strips. Eliminates `SymBuf` (100 MB), `lit`/`one` heap Vecs (25 MB), `Runs.runs` (130 MB), `CAP=127` splitting/merging, `records_injective`, and `within_cap`.
- **`V2_M2_INREG_ELIM`:** Replaces `Narrow` bit-packed arena + `FlatSlice` with `Node16` (direct `u16` links, zero shift/mask, B5-verified unchecked indexing) + `words: Vec<u128>` in-register word concatenation (`ux | (uy << (wx * 8))` for `85.3%` of joins) + direct `inline16` sealing, preserving `rle_meta` and `interval_rle`.
- **`V2_M3_STREAM_INREG`:** `V2_M1 + V2_M2` combined.
- **`V2_M4_FULL_STACK`:** `V2_M3 + Direct Hoisted Speller` (`A3_3_DIRECT_FAST`).

| Arm (v2) | Fresh W=4 `cpu_ms` (`dCPU%`) | PF W=4 `cpu_ms` (`dCPU%`) | PF W=1 `cpu_ms` (`dCPU%`) | Stage Diagnostic (PF W=1, `ms`) |
|---|---:|---:|---:|---|
| `BASE` | 2794.5 (+0.00%) | 2155.9 (+0.00%) | 2076.3 (+0.00%) | `huff+mtf=534 (+p1~236) ind=461 wir=119 chs=220 irle=29 emt=503` |
| `V2_M1_STREAM_FRONT` | 2799.4 (+0.18%) | 2202.7 (+2.17%) | 2151.4 (+3.62%) | `huff+mtf+p1=825 (+55ms!) ind=460 wir=117 chs=215 irle=27 emt=490` |
| `V2_M2_INREG_ELIM` | 2768.4 (-0.93%) | 2171.9 (+0.74%) | 2096.4 (+0.97%) | `huff+mtf=523 ind=409 (-52.5ms!) wir=116 chs=222 irle=27 emt=490` |
| `V2_M3_STREAM_INREG` | 2905.2 (+3.96%) | 2154.3 (-0.07%) | 2168.3 (+4.43%) | `huff+mtf+p1=822 ind=408 wir=119 chs=219 irle=28 emt=485` |
| `V2_M4_FULL_STACK` | 2705.0 (**-3.20%**) | 2125.9 (**-1.39%**) | 2101.0 (+1.19%) | `huff+mtf+p1=822 ind=418 wir=117 chs=221 irle=27 emt=467` |

*(At W=1 fresh, `BASE` first-round fault variance inflated `BASE` to `2841.7 ms`, making fresh W=1 deltas `-5.3%..-6.6%` while zero-fault `PF` W=1 was `+0.97%..+4.43%` — confirming the prefaulted & W=4 medians as the true compute signal.)*

**Measured costs that killed v2:**
1. **`StreamOpenSink` (`+55 ms` on front+pass1):** In `BASE`, `SymBuf` (~100 KB/block) and `Runs.runs` (~140 KB/block) already fit inside 256 KiB L2, and each stage (`huff`, `front_mtf`, `pass1_outq`) keeps its own L1d tables hot uninterrupted. Interrupting `decode_runs_bmi2` every 1 KiB (`~100k` times/copy) incurs AVX2/BMI2 transitions (`vzeroupper`), MTF register save/restore, and **evicts Huffman LUTs (4–12 KiB) + `STEPS` (2.5 KiB) + `Slot8`/active `OutQ` chunks (> 20 KiB) against each other inside 32 KiB L1d**.
2. **`InRegElim` (`-52.5 ms` on `induce` = `-1.9%` of decoder, negated in PF by L2 eviction):** Eliminating 85.3% of `FlatSlice` copies plus all arena bounds checks and bit-packing cut `induce` from `461.4 ms` to `408.9 ms` (`-11.4%`), proving `ind_elim` is fundamentally bound by **dependent L2 pointer-chasing latency across `10.68M` doubly-linked list mutations**, not word copying — and adding a `155 KiB` `inreg_words` array expanded the elimination working set to `310 KiB`, spilling 256 KiB L2.

---

## 3. Angle 2: Recover Fast Consumers That Lost Only on Set-Up

Script: [stage_angle2_warm.py](stage_angle2_warm.py) | Raw output: [angle2-warm.txt](angle2-warm.txt).

- **Grammar-cut emission (`#2901`):** `#2901`'s 1.65× was 4-worker wall on 1 block (`G_1` CPU was 1.41× slower). On Wikidata ×4 (1,724 blocks, 99.4% worker busy), in-block splitting saves `<= 0.85%` (`#2782`), and removing `chase_pages` completely (`O2A_FREE_CHASE_ONLY`) caps at **`-4.18%` W=4 / `-6.31%` W=1** — failing `< 15%`.
- **Pair doubling (`packed-pair-walk-l3`):** Measured L2-warm per-block `chase_pages + emit` across all 233 Open blocks (scaled ×4 = 932 blocks, 100% byte+CRC exact), comparing `BASE` (`7.89 B/visit`), `Q1` (1 inline-capped doubling round, `14.40 B/visit`, `-45.2%` visits), and `Q2` (2 rounds, `19.11 B/visit`, `-58.7%` visits) with a matched code-agnostic fast speller (`spell_codes_until_long`):

| Arm (ZERO Construction Cost) | Avg Dict Size / Block | `chase_x4` | `emit_x4` | `tot_x4` | Marginal Save vs Fast BASE | % Whole Fresh (`2751.7 ms`) | % Whole PF (`2086.5 ms`) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `BASE_shipped_spell` | 1,706 codes (`26.7 KiB`) | 207.9 ms | 423.0 ms | 630.9 ms | +52.3 ms | +1.90% | — |
| `BASE_fast_spell` | 1,706 codes (`26.7 KiB`) | 198.8 ms | 379.9 ms | 578.7 ms | +0.0 ms | 0.00% | 0.00% |
| `Q1_fast_spell` | 5,945 codes (`92.9 KiB`, spills L1d) | 124.5 ms | 308.8 ms | 433.3 ms | **-145.4 ms** | **-5.28%** | **-6.97%** |
| `Q2_fast_spell` | 29,555 codes (`461.8 KiB`, spills L2!) | 101.7 ms | 322.7 ms | 424.4 ms | **-154.3 ms** | **-5.61%** | **-7.39%** |

**Verdict: KILLED AT CEILING (`< 15%`).** Even if construction produced `Q1` or `Q2` completely for free (0 ms), whole-decoder CPU drops by only **5.28%–5.61%** fresh (**6.97%–7.39%** prefaulted) — or **7.18%–7.50%** even crediting `BASE_shipped -> fast_spell`. The physical killer is **dictionary working-set explosion**: `BASE`'s `26.7 KiB` fits in 32 KiB L1d; `Q1` (`92.9 KiB`) spills L1d into L2; `Q2` (`461.8 KiB`) spills 256 KiB L2 into L3, causing `emit` to *regress* from `308.8 ms` to `322.7 ms`.

---

## 4. Angle 3: Write the Result Once (Streaming Stores + Register CRC on Fresh Output)

Script: [stage_angle3.py](stage_angle3.py) | Raw outputs: [angle3-w4.txt](angle3-w4.txt), [angle3-w1.txt](angle3-w1.txt). All 8 arms passed 100% byte-exact verification on `838,800,784` B.

| Arm | Fresh W=4 `cpu_ms` (`dCPU%`) | PF W=4 `cpu_ms` (`dCPU%`) | Fresh W=1 `cpu_ms` (`dCPU%`) | PF W=1 `cpu_ms` (`dCPU%`) |
|---|---:|---:|---:|---:|
| `BASE` | 2915.7 (+0.00%) | 2150.9 (+0.00%) | 2648.3 (+0.00%) | 2051.6 (+0.00%) |
| `A3_1_NT_REGCRC` (8 KiB L1d staging + reg-CRC + `_mm256_stream_si256`) | 2963.8 (**+1.65%**) | 2270.3 (**+5.55%**) | 2743.4 (**+3.59%**) | 2080.0 (**+1.39%**) |
| `A3_2_ORD_REGCRC` (changed #1: same staging + reg-CRC, `_mm256_storeu_si256`) | 2849.3 (-2.28%) | 2219.8 (+3.20%) | 2644.1 (-0.16%) | 2042.8 (-0.43%) |
| `A3_3_DIRECT_FAST` (changed #2: zero staging, 2× hoisted direct spell + tile CRC) | 2810.7 (**-3.60%**) | 2168.4 (+0.81%) | 2611.8 (-1.38%) | 2027.5 (-1.17%) |

**Measured costs that killed Angle 3:**
1. **Fresh pages are NOT cache-cold after kernel zeroing (`+91..+115 ms` NT penalty):** On Linux x86-64, demand-zero minor faults run `clear_page_erms` (write-allocating every 4 KiB page directly into L1d/L2 on the faulting core!). Issuing `_mm256_stream_si256` immediately afterward hits **L1/L2-cached Modified lines**, forcing hardware cache-line flush/invalidation plus WC-buffer serialization (`O3B` NT floor is `+91.0 ms` slower than `O3A` ordinary floor; `A3_1` is `+114.5 ms` slower than `A3_2`!).
2. **Staging cost exceeds CRC re-read saving (`+39..+51 ms`):** Variable-length words require an aligned L1d staging buffer before 32B-aligned NT writes. Copying 838.8 MB through an 8 KiB staging buffer costs `+38.6..+51.4 ms`, exceeding the `~2.5%` L1d tile-CRC re-read cost.
3. **Zero-staging direct hoisted speller (`A3_3_DIRECT_FAST`)** recovers `-3.60%` W=4 / `-1.38%` W=1 (logged as a small note; well below the 10% breakthrough bar).

---

## 5. Angle 4: Open Challenger ("Assume the Current Design Is Wrong")

Script: [stage_angle4.py](stage_angle4.py) | Raw output: [angle4-limit-sweep.txt](angle4-limit-sweep.txt).

### Challenger 4A: Full-Contraction SLP Decoder (`LIMIT = 0`, `m = 1`: Zero `OutQ16`, Zero `edges`, Zero `wire`, Zero `chase`, Zero `u16` Tape) & `LIMIT` Spectrum

**Hypothesis:** Open's `OutQ16 + edges[m] + chase + u16 tape` machinery (`39.6%` of total CPU) exists only because `LIMIT = 16` retains `114,024` thin rows/block. What if we retain only the single marked row (`LIMIT = 0, m = 1`), collapsing BWT inversion into a single Rauzy-Veech straight-line program? Or what if `LIMIT = 16` is far from optimal on 0.5.33 Qbase?

**Cheapest decisive kill-test:** Run exact elimination at `LIMIT = 0` (20-block sample, scaled ×4 = 932) and the full 100% byte+CRC exact Qbase pipeline across `LIMIT in {1, 2, 4, 8, 12, 16, 24, 32, 48, 64}` on all 233 Open blocks (scaled ×4 = 932):

| `LIMIT` | `m/blk` | `ns/blk` | `steps/blk` | `words/blk` | `ind_ms` | `wir_ms` | `chs_ms` | `irle_ms` | `emt_ms` | Post-P1 Sum (`ms`) | Delta vs `LIMIT=16` |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **0 (Challenger 4A)** | **1** | **52,990** | **97,534** | — | **4,168.2** (elim) | 0.0 | 0.0 | — | — | **5,280.2** (construct-only!) | **+4,002 ms (KILLED 4.7×)** |
| 4 (102/233 fit u16) | 33,496 | 3,017 | 10,408 | 1,195 | (partial) | — | — | — | — | overflows `u16` codes | infeasible |
| 8 | 87,512 | 5,519 | 18,771 | 2,265 | 755.8 | 138.6 | 140.9 | 26.2 | 403.4 | 1,464.9 | +187.2 ms |
| 12 | 103,106 | 3,999 | 13,973 | 1,905 | 571.2 | 120.2 | 173.6 | 25.1 | 429.9 | 1,320.0 | +42.3 ms |
| **16 (shipped)** | **114,024** | **3,240** | **11,455** | **1,706** | **469.1** | **115.4** | **200.4** | **25.7** | **467.1** | **1,277.7** | **+0.0 ms** |
| 24 | 132,095 | 2,350 | 8,591 | 1,475 | 351.9 | 103.0 | 241.3 | 25.5 | 514.7 | 1,236.4 | -41.3 ms (-1.5%) |
| 32 | 145,294 | 1,879 | 7,021 | 1,319 | 284.8 | 91.8 | 261.1 | 24.4 | 528.3 | 1,190.4 | -87.3 ms (~-2.3% net) |
| 48 | 164,869 | 1,385 | 5,253 | 1,102 | 213.3 | 90.5 | 301.0 | 23.7 | 557.6 | 1,186.1 | -91.6 ms (flat vs 32) |
| 64 | 178,432 | 1,142 | 4,320 | 968 | 176.2 | 90.1 | 357.7 | 25.1 | 594.1 | 1,243.2 | -34.5 ms |

**Verdict on Challenger 4A:**
1. **`LIMIT = 0` full-contraction SLP decoder is DECISIVELY KILLED:** Eliminating short runs (`w = 1..16`) explodes thick strips **16.4×** (`3,240 -> 52,990`), node count to `~53k` (> 1 MiB arena, blowing L2), and elimination steps **8.5×** (`11,455 -> 97,534`), costing **`5,280 ms` for construction alone** (`4,168 ms` elimination) — **4.7× slower** than Open's entire construct+chase (`1,119 ms`) and **1.87× slower** than the entire decoder.
2. **Conservation Law across `LIMIT in {8..64}`:** Raising `LIMIT` from 16 to 32 cuts `induce + wire` by `-208 ms` at the cost of `+122 ms` in `chase + emit` (plus `~+20 ms` in wider-run Pass 1), capping the entire 64× parameter frontier at `~-2.3%` (`-65 ms`).

### Changed Mechanisms for Angle 4: Challengers 4B & 4C
- **Challenger 4B (Zero-Intermediate Streaming Architecture — removing `SymBuf` + `Runs` + `FlatSlice`, target surface `46.6%`):** Built and verified 100% byte-exact as `V2_M1..M4` above; peaked at **`-3.20%` fresh / `-1.39%` prefaulted** (killed by 32 KiB L1d thrashing in 1 KiB chunk fusion and L2 pointer-chase dominance in `ind_elim`).
- **Challenger 4C (Run-Length FM-Index / Zero-`edges` Backward Rank Search, target surface `39.6%`):** Killed by the empirical floor measured in `A1_M3` (`15.9 ns/step` just for directory+tile lookup without rank counting: `106.3M` retained visits × `>= 15.9 ns` = `>= 1,690 ms`, already slower than Open's entire `1,119 ms` construct+chase).

---

## 6. Strategic Implications for 10 GB/s

On the `&[u8] -> Vec<u8>` fresh-output contract, 0.5.33 Qbase sits on a remarkably flat floor:
- **~22% on VM** (bare-metal split pending i9 user/sys ledger) is irreducible kernel page zeroing.
- The remaining **~78%** is partitioned across seven L2-resident, SIMD/LUT-saturated stages (`10%` Huffman, `10%` MTF, `8.5%` Pass 1, `16.4%` Elimination, `4%` Wire, `7.4%` Chase, `16.7%` Emit+CRC).
- **No single-stage rewrite or local fusion clears 10%, let alone 43%.** Moving materially toward 10 GB/s requires either:
  1. **Contract change (`decode_into` / caller-owned reusable output buffer, owner-only API decision):** immediately removes the ~22% fresh-page zeroing floor on the VM (and corresponding bare-metal zeroing/fault cost on i9).
  2. **Algorithmic breakthrough on `ind_elim` (`268 ms` / `10.68M` L2 pointer-chasing steps) stacked with `LIMIT` re-tuning and minor notes (`A3_3_DIRECT_FAST` `-3.6%`, `LIMIT=24..32` `-2.3%`):** only a genuinely pointer-chase-free elimination algorithm (not `Node16`/`u128` tweaks or direct tracing) can shrink `ind_elim` enough to unlock lower `LIMIT`s and compound savings across `ind + chase + emit`.

## Artifacts in This Directory

- [PROTOCOL.md](PROTOCOL.md) — frozen ceiling gate and oracle protocol
- [stage_ceilings.py](stage_ceilings.py), [ceilings-w4.txt](ceilings-w4.txt), [ceilings-w1.txt](ceilings-w1.txt) — Phase 1 whole-decoder oracle screen
- [stage_base_prof.py](stage_base_prof.py), [base-profile.txt](base-profile.txt) — exact 12-stage baseline profile of 0.5.33 Qbase on VM
- [stage_angle1.py](stage_angle1.py), [angle1-w4.txt](angle1-w4.txt), [angle1-w1.txt](angle1-w1.txt) — Angle 1 v1 (zero-`OutQ16` bwd-`LF`, fused MTF, zero-elim `Tile8`+`u128` trace)
- [stage_angle1_v2.py](stage_angle1_v2.py), [angle1-v2-w4.txt](angle1-v2-w4.txt), [angle1-v2-w1.txt](angle1-v2-w1.txt) — Angle 1 v2 / Challenger 4B (`StreamOpenSink`, `InRegElim`, stacked `V2_M4`)
- [stage_angle2_warm.py](stage_angle2_warm.py), [angle2-warm.txt](angle2-warm.txt) — Angle 2 L2-warm pair-doubling consumer ceiling
- [stage_angle3.py](stage_angle3.py), [angle3-w4.txt](angle3-w4.txt), [angle3-w1.txt](angle3-w1.txt) — Angle 3 NT + register-CRC and changed mechanisms
- [stage_angle4.py](stage_angle4.py), [angle4-limit-sweep.txt](angle4-limit-sweep.txt) — Angle 4 Challenger 4A (`LIMIT=0` full contraction & `LIMIT=1..64` spectrum)
- [findings.tsv](findings.tsv) — machine-readable summary of all measured arms
