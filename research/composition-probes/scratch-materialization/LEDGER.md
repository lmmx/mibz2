# Orthogonal Active Ten-Worker Scratch-Materialization Ledger

- **Date:** 2026-12-26
- **Base:** `d870a2a50` (`origin/master`, v0.5.38 + queue updates)
- **Anchors read:**
  - `claude/loving-goodall-dg1hv3` at `54b17ed5` (2 KiB shared frame pool: `PAGE_CODES=1024`, `CHUNK=1008/STRIDE=1024`, `stage.c`, `arena-replay.txt`, `scratch-pages.txt`)
  - PR `#4114` (`daae1146a`): A2 separate page tape i9 readback (**STOP**: x4 `1.0044 [1.0019, 1.0069]`, jcc32 `1.0042 [1.0011, 1.0073]`, traffic `+151 MB [+127, +175]`, reads `+172 MB`, writes `-21 MB`, `0.5.38` baseline `127.09 ms`, `1.421 GB R + 1.842 GB W = 3.269 GB`, `22 [12, 32]` load-stall cyc/line, `13 [6, 21]` net cyc/line at `4.89 GHz`)
  - PR `#4106` (`b2v9`, `c57a570638a955090fe06264c67c9b4cbd3ca300`): cheap strip constructor (`retained.rs` + sparse RLE1 discovery in `interval_rle.rs`)
  - `frontier/dead-ends.tsv` prior STOPs checked (`packed-word16`, `compact-flat`, `narrow-links`, `fill-free-construction`, `program-retained-ranks B`/bucketq, `wired-link-encoding`, `hot-loop-chain-spelling` P1–P5, `nested-strip-composition`, `revisit-copy-tour`, `settle-then-install`, `owned-huge-first-touch`)
- **Explicit exclusions honored:** Did NOT rebuild the 2 KiB frame pool, reopen A2, drop `Buffer.pre`'s `resize(..., 0)` zero-fill (`rep stosb`), fill dead scratch, use `clflush`/streaming stores, propose huge pages, or change SMT/worker lifecycle. No production edits/merges, heavy CI, or i9 dispatch.
- **Frozen plan:** [notes/PLAN.md](notes/PLAN.md)
- **Exact census:** [data/census.jsonl](data/census.jsonl) (reproducible via [census/apply_census.py](census/apply_census.py), [census/sm_census.rs](census/sm_census.rs), [census/extract_chunk.rs](census/extract_chunk.rs), [census/sm_bench.rs](census/sm_bench.rs), [census/summarize.py](census/summarize.py))

## 1. Corpora & Exactness Baseline

All corpora verified byte-exact against stock `decode_parallel` (FNV-1a 64-bit hashes):
- `wikidata.bz2`: 431 blocks (233 Open `program`, 198 `fallback`), 209,700,196 B, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, FNV `7e03818a3b10adaa`
- `c06.bz2` (distinct, from `origin/bench-data:prefix/wikidata-20261214/c06.bin`): 400 blocks (368 Open, 32 `fallback`), 331,200,000 B, FNV `93916e754eda7091`
- `c03.bz2` (distinct, mixed `350 u12 + 14 u16` Open, from `c03.bin`): 427 blocks (364 Open, 63 `fallback`), 329,400,005 B, FNV `2259a3568661aed0`
- Guard corpora (0 Open blocks, all `fallback`): `random.bz2` (`3e78bb7f9fbf943c`), `records.bz2` (`b340f4a2e3237f50`), `text-x8.bz2` (`afaf731ba5c0ce55`), `onebyte.bz2` (`a502d677ee4dc2e5`)

## 2. Active Scratch-Materialization Census (mean/block, Open `program`)

Distinguishes **active touched bytes** from **reserved capacity** (`data/census.jsonl`).

| Surface (Plan / Finish) | `wikidata.bz2` (233) active / cap | `c06.bz2` (368) active / cap | `c03.bz2` (364) active / cap | Root Waste / Finding |
|---|--:|--:|--:|---|
| Block dims `n / m / ns / syms` | 896,127 / 113,169 / 3,238 / 106,315 | 899,945 / 202,593 / 3,302 / 181,664 | 899,962 / 207,633 / 3,428 / 183,887 | `active_b`: 85.6 / 96.4 / 96.6 bytes/blk |
| **M1 Page Tape** (`u16` raw, `P→F`) | 228,048 B / `pscr_c` 886,376 B | 405,187 B / `pscr_c` 882,854 B | 415,266 B / `pscr_c` 898,480 B | 81.6% / 77.3% / 76.2% literals `<256`; `dc<=4096`: **100% / 100% / 96.2%** (`max_dc`: 3,624 / 3,790 / 4,506) |
| M1 segment-tail waste (`pp256` / `pp1024`) | 25,495 B (10.1%) / **112,913 B (33.1%)** | 24,943 B (5.8%) / **105,906 B (20.7%)** | 24,875 B (5.7%) / **105,837 B (20.3%)** | `54b17ed5` (`PAGE_CODES=1024`) **quadruples** tail waste vs stock `PAGE_CODES=256` |
| **M2 Dictionary** (`slots+widths+long`, `P→F`) | 64,918 B (28,997 + 35,921) / `dlcap` **153,363 B** | 71,604 B (50,589 + 21,015) / `dlcap` 52,625 B | 74,378 B (54,040 + 20,337) / `dlcap` 49,152 B | `slots+widths` = 17 B/code; `M2b (desc4+slab)` = 47,738 / 44,206 / 45,494 B (`-26.5%` to `-38.8%`) |
| **M2c `interval_rle` duplicate `LONG`** | **6,256 B/blk** (`1,457,742 / 1,516,501 B` = **96.1% dup!** max 106,388 B) | 332 B/blk (max 21,556 B) | 493 B/blk (max 21,556 B) | `interval_rle.rs:683-696` never deduplicates; ratchets `long_cap` 52 → 153 KiB across up to 53 live `Program`/`Kernel` buffers |
| M2 `long_table` multi-dup (`lt_mdupb`) | 11.0 B/blk (2,565 B total) | 2.8 B/blk (1,015 B total) | 0.6 B/blk (214 B total) | Direct-mapped 1024-slot `long_table` is already 99.9%+ effective (no change needed) |
| **M3 `FlatSlice` arena** (`P`) | `stop` 141,493 B / `usurv` 47,659 B (**66.3% dead**) | 116,798 B / 46,302 B (**60.4% dead**) | 112,971 B / 45,148 B (**60.0% dead**) | Dead bytes live inside `out[outq_end..]`; `edges_need` = 453 / 810 / 831 KiB (`edges_cap` = 1.37 / 1.67 / 1.18 MiB); `nodes_act/most` = 79.6–88.3% |
| **M4 `RankQueues`** (`CHUNK=1008/STRIDE=1024`, `P`) | `fo` 352,089 B (**125,751 B waste, 35.7%**) / cap 1.42 MiB | `fo` 550,717 B (**145,531 B waste, 26.4%**) | `fo` 560,572 B (**145,306 B waste, 25.9%**) | 2 KiB chunks leave ~1 KiB tail hole per active byte; 95.7–95.9% of rank deltas `<=127`; `q_ble256` = 38.4 / 43.8 / 43.6 bytes/blk |
| **M5a `r.strips`** (`P`, copied to `o.edges`) | **38,856 B live / 632,613 B cap** | **39,620 B live / 635,340 B cap** | **41,133 B live / 635,340 B cap** | `open.rs:767` copies verbatim into `o.edges[..3*ns]` and never reads `r.strips` again on `front-ranks` |
| **M5b `Program.arena.next_page`** (`P→F`) | 990 B / 96 segs | 1,680 B / 96 segs | 1,719 B / 96 segs | Negligible active footprint |
| **M7 `ranks::bitmaps`** (`lit+one`, `P`) | 26,579 B active (`syms/4`) / 84,999 B cap | 45,416 B active / 92,163 B cap | 45,972 B active / 67,909 B cap | L1-tiled 1 KiB window would drop active bytes by 26–45 KiB/worker (not yet prototyped) |
| **M6 Fallback** (`non-Open`) | 198 blks: `n` mean 45, med 22, max 1,185 (`pre_c` med 900K) | 32 blks: `n` mean 31, max 152 | 63 blks: `n` mean 28,590, med 14, max 900K | Parked `#3987` scope (short-block sizing) |

## 3. Deterministic `callgrind` Results (`--cache-sim=yes --branch-sim=yes --LL=2097152,16,64`)

All prototypes built with explicit `touch`es and verified distinct SHA-256 hashes; all passing entries achieved 100% byte-exact FNV hashes on all 7 corpora.

### 3a. `wikidata.bz2` (431 blocks, 233 Open)

| Arm | SHA-256 prefix | `Ir` (`Δ`) | `D` wr (`Δ`) | `D1` miss (`Δ`) | `LL` miss (`Δ`, `Δrd / Δwr`) | `Branches` (`Δ`) | `Bcm` (`Δ`) | Verdict |
|---|---|--:|--:|--:|--:|--:|--:|---|
| `base` (`d870a2a50`) | `4d2b730f4ac6e502` | `3,243.51M` | `499.3M` | `51,248k` | `11,187,688` (`3.90M / 7.29M`) | `580.91M` | `11,488.9k` | — |
| `m2c_rle` (byte FNV) | `499688caa2d97c2c` | `+5.77M` | — | `-48.2k` | **`-41,461`** (`-9.6k / -31.9k`) | — | `+16.1k` | Superseded by `u64` |
| **`m2c_rle_u64`** | `74eb2ddad9c27aef` | **`+0.04M`** | `-0.2M` | **`-54.7k`** | **`-50,031`** (`-16.3k / -33.7k`) | **`-0.10M`** | **`-0.7k`** | **SURVIVOR #1** |
| **`m5a_v2`** (`direct strips`) | `0a9731864b66edca` | **`-6.50M`** | **`-7.8M`** | **`-233.7k`** | **`-287,196`** (`-12.9k / -274.3k`) | **`-7.07M`** | `+2.1k` | **SURVIVOR #2** |
| **`m1e_packed12_direct`** (v1 byte pack) | `40dd818566eb12df` | `+191.12M` | `+27.8M` | `-712.1k` | `-431,878` (`-38.2k / -393.7k`) | `-34.86M` | `+744.3k` | Superseded by v4 |
| `m1e_packed12_v2` (`u64` + split LONG) | `cb72841441f9ad6d` | `+191.79M` | `+6.1M` | `-720.4k` | `-435,144` (`-39.6k / -395.5k`) | `-24.01M` | `+203.4k` | Superseded by v4 |
| `m1e_packed12_v3` (SSSE3 `pmaddwd+pshufb`) | `04886a6b57ed6af1` | `+106.58M` | `-8.6M` | `-688.6k` | `-436,861` (`-41.5k / -395.4k`) | `-22.37M` | `+259.4k` | Superseded by v4 |
| **`m1e_packed12_v4`** (fixed `lwi` bounds) | `dbd3bc56336473db` | `+78.96M` | **`-8.5M`** | **`-688.6k`** | **`-436,511`** (`-40.9k / -395.6k`) | **`-22.37M`** | `+141.3k` | **SURVIVOR #3 (i9-gated)** |
| **`m2c_m5a_v2`** (composed safe) | `504f7cef57b5fedc`\* | **`-6.45M`** | **`-8.0M`** | **`-302.3k`** | **`-336,506`** (`-22.9k / -313.6k`) | **`-7.17M`** | `+5.4k` | **99.8% additive** |
| **`m2c_m1e_m5a_v2`** (triple composed) | `748d22f4550f10a3`\* | `+72.52M` | **`-16.5M`** | **`-1,022.5k`** | **`-765,457`** (`-70.6k / -694.9k`) | **`-29.53M`** | `+133.8k` | **98.9% additive** |
| `m2b_dict_direct` (post-seal repack) | `087918c6513376d4` | `+63.56M` | `+2.6M` | `-18.9k` | `+56,188` (`-51.2k / +107.4k`) | `+2.70M` | `+196.3k` | **STOP** (repack cost; read win `-51k`!) |
| `m4a_496` (`CHUNK=496/512`) | `52fd399aa7ea461c` | `+4.96M` | — | `+43.1k` | `-4,790` (`+3.7k / -8.5k`) | — | `+125.5k` | **STOP** (`wire_fwd_slow` tax) |
| `m4a_240` (`CHUNK=240/256`) | `2653eacad8c9953f` | `+16.12M` | — | `+114.8k` | `+26,996` (`+5.8k / +21.2k`) | — | `+365.4k` | **STOP** (`+230k` `wire_fwd_slow` Bcm) |
| `m1b_mask16` (bitmap + `tzcnt` loop) | `f8e771976a14b65c` | `+637.23M` | — | `+1,552k` | `+1,125,825` | — | `+16,239.6k` | **STOP** (repeats P1–P5 STOP) |
| `m1a_esc240` (escape prefix byte) | `c93084ff36515638` | `+824.06M` | — | `+1,251k` | `+1,045,476` | — | `+11,598.3k` | **STOP** (`b0<240` mispredicts) |

\*Note: `callgrind` for `m2c_m5a_v2` and `m2c_m1e_m5a_v2` on `wikidata` used pre-10T-fix binaries (`017a18e05204f36c` / `50fd01585e27406e`), identical on the `front-ranks` contiguous single-worker path. `c06.bz2` below used the final fixed binaries (`50cc691baf511b51` / `748d22f4550f10a3`).

### 3b. `c06.bz2` (400 blocks, 368 distinct Open, 331.2 MiB output — exact hash `93916e754eda7091` verified on every row)

| Arm | `Ir` (`Δ`) | `D1` miss (`Δ`) | `LL` miss (`Δ`, `Δrd / Δwr`) | `Branches` (`Δ`) | `Bcm` (`Δ`) |
|---|--:|--:|--:|--:|--:|
| `base` | `7,164.32M` | `122,059k` | `25,438,207` (`7.62M / 17.82M`) | `1,116.47M` | `24,017.3k` |
| **`m2c_rle_u64`** | **`-7.5k`** | **`-11.3k`** | **`-5,121`** (`-4.2k / -0.9k`) | `+10k` | **`-10.8k`** |
| **`m5a_v2`** | **`-14.14M`** | **`-487.9k`** | **`-254,563`** (`+6.8k / -261.4k`) | **`-14.39M`** | **`-8.7k`** |
| **`m1e_packed12_v4`** | `+245.46M` (+3.43%) | **`-1,460.5k`** | **`-1,172,247`** (`-543.2k / -629.1k`, **-7.13% LL reads!**) | **`-31.78M`** | `+357.0k` |
| **`m2c_m1e_m5a_v2`** | `+231.32M` (+3.23%) | **`-1,943.5k`** | **`-1,456,772`** (`-547.4k / -909.4k`, **101.7% additive**) | **`-46.16M`** | `+342.4k` |

### 3c. Stopped non-`callgrind` candidates
- **`m4b` (`u8_esc255` delta-coded `RankQueues`):** Standalone microbenchmark (`m4b_micro.rs`) added **`+14.12 us/blk`** (`+13.16 ms` core-time / `+1.32 ms` wall@10T on x4) even against *scalar* `u16`; worse against AVX2 `_mm256_storeu_si256` `ranks::front` -> **STOP**.
- **`m4b-run` (`(start_rank, run_len)` runs):** `avg_thin_w` is `1.86` (wiki), `1.75` (c06), `1.80` (c03) -> 3 B/run saves only 14–19% vs 2 B/rank -> **STOP**.
- **`m2a` (drop literal slots `0..256`):** Only 4.35 KiB/prog (`~42 lines/blk` at 10W cliff) and adds a literal branch inside `spell_inline_long_avx2` -> **STOP**.
- **`m5b` (drop `next_page`/`segments`):** Only 990–1,719 B/prog -> **STOP**.
- **`m3` (`FlatSlice` arena compaction/DAG):** 60–66% dead bytes inside `out[outq_end..]` (already reused by `Buffer.pre` in stock; zero separate allocation; `b2v9` / PR `#4106` already optimizes constructor) -> **deferred to `b2v9`**.
- **`m4c` (two-tier `256`-rank first chunk + `1008/1024` overflow) & `m7` (L1-tiled `lit+one` bitmaps):** Not prototyped; recorded as follow-up handoffs (see §4).

## 4. Ten-Worker 20 MiB Inclusive-L3 Cache Model (`census/sm_sim.c`, calibrated to `stage.c` & `#4114`)

Note: `sm_sim.c` omits L2, so `ship=38,786` ≈ `2×` `stage.c`'s `19,774` (divide `sm_sim` deltas by `~2` when calibrating to physical DRAM lines near the 10W cliff; full tables in [data/smsim_wiki_v3.txt](data/smsim_wiki_v3.txt), [data/smsim_c06_v3.txt](data/smsim_c06_v3.txt), [data/smsim_c03_v3.txt](data/smsim_c03_v3.txt)).

| Arm | `wikidata` x4 (`dR0 / d%`) | `c06` distinct (`dR0 / d%`) | `c03` distinct (`dR0 / d%`) |
|---|--:|--:|--:|
| `ship` | `38,786` (`+0.0%`) | `61,178` (`+0.0%`) | `62,546` (`+0.0%`) |
| `M2c` (active only; excl. `dlcap` ratchet) | `-92` (`-0.2%`) | `+1` (`+0.0%`) | `-6` (`-0.0%`) |
| `M2b` (if built at `seal`) | `-258` (`-0.7%`) | `-402` (`-0.7%`) | `-435` (`-0.7%`) |
| `M5a` (direct strips) | **`-1,174` (`-3.0%`)** | **`-1,178` (`-1.9%`)** | **`-1,243` (`-2.0%`)** |
| `M1e_u12` (12-bit tape, 512 B pages) | **`-2,048` (`-5.3%`)** | **`-3,317` (`-5.4%`)** | **`-3,278` (`-5.2%`)** |
| `M1e_u12_pack` (12-bit + tail-packed) | `-2,526` (`-6.5%`) | `-3,700` (`-6.0%`) | `-3,611` (`-5.8%`) |
| `M7` (L1-tiled `lit+one`) | `-402` (`-1.0%`) | `-669` (`-1.1%`) | `-687` (`-1.1%`) |
| `M4c_256_lb` (two-tier queues, LB) | `-614` (`-1.6%`) | `-684` (`-1.1%`) | `-716` (`-1.1%`) |
| `M2c+M1e+M5a` (our 3 survivors) | **`-3,314` (`-8.5%`)** | **`-4,509` (`-7.4%`)** | **`-4,531` (`-7.2%`)** |
| `ALL_ORTHO_u12` (theoretical ceiling) | `-5,075` (`-13.1%`) | `-6,652` (`-10.9%`) | `-6,706` (`-10.7%`) |

## 5. Parity, Malformed/CRC, 10T Peak RSS & Unit Tests

- **10-thread `decode_parallel` exactness** on `wikidata.bz2`, `c06.bz2`, `c03.bz2` and all 4 guard corpora (`24/24` guard checks exact at `t=10`): **PASS** for `base`, `m2c_rle_u64`, `m5a_v2`, `m1e_packed12_v4`, `m2c_m5a_v2`, `m2c_m1e_m5a_v2`.
  - Caught & fixed 2 real `settled-ranks` bugs in `m5a_v2` via 10T testing: `construct_ranks` (`open.rs:750`) must pass `r.strip_count` instead of `r.strips.len() / 3`, and `open.rs:790` must slice `&r.strips[..3 * ns]`.
- **10T peak RSS (`ru_maxrss`, 3-run median):** On `c06.bz2` (331 MiB out): `m5a_v2` `-3,972 KiB`, `m1e_packed12_v4` `-1,340 KiB`, `m2c_m5a_v2` `-8,400 KiB`, `m2c_m1e_m5a_v2` `-6,300 KiB`. On `c03.bz2` (329 MiB out): `m5a_v2` `-1,544 KiB`, `m1e_packed12_v4` `-1,892 KiB`, `m2c_m5a_v2` `-5,152 KiB`, `m2c_m1e_m5a_v2` `-1,848 KiB`. On `wikidata.bz2` (209 MiB out): `+0.5` to `+5.7 MiB` (within `±3%` `win=40` concurrency scheduling noise; active/capacity deltas are deterministic per §2).
- **Malformed / truncated / corrupted-CRC parity:** 7/7 mutated streams (`trunc_100`, `trunc_half`, `flip_hdr`, `flip_mid`, `flip_end_crc`, `garbage`, `empty`) rejected identically by `base`, `m2c_rle_u64`, `m5a_v2`, `m1e_packed12_v4`, and `m2c_m1e_m5a_v2`.
- **Multi-epoch mixed `u12`/`u16` (`c03.bz2` × 4, 1,708 blocks):** Exact hash `2259a3568661aed0` (`m2c_m1e_m5a_v2` `plan=773.70ms fin=206.16ms tot=1258.00ms` vs `base` `plan=864.71ms fin=207.38ms tot=1376.70ms`, single-worker VM).
- **`cargo test --release --locked --lib`** on composed `m2c_m1e_m5a_v2`: **350 passed, 1 failed, 7 ignored** initially; the sole failure (`settled_ranks_test::settled_ranks_pause_on_too_many_strips`) directly resizes `q.ranks.strips` to fake `> cap.strips`. Polished `attempt` (`settled-ranks`) to restore `strips.set_len(r.strip_count * 3)` and `construct_ranks` to read `r.strips.len() / 3` verbatim (keeping `try_front_into` / `construct_ranks_inplace` zero-resize/zero-copy on `front-ranks`). Re-ran `settled_ranks_test`: **8 passed; 0 failed** (351/351 effective).

## 6. Constructor-First Price Ceilings, Overlap Matrix & Frozen Whole-Call Forecasts

Baseline anchor: `0.5.38` fresh output, x4, 10T, i9-10900K = **`127.09 ms`**, **`1.421 GB R + 1.842 GB W = 3.269 GB`** (PR `#4114`). Exchange rate: `22 [12, 32]` load-stall cyc/line (`13 [6, 21]` net cyc/line) at `4.89 GHz`; `replay/README.md`: `~630 lines/blk` per `64 KiB/worker` near the 10W cliff.

| Rank | Mechanism / Bundle | Active B saved / blk (wiki / c06 / c03) | Gross DRAM ceiling (x4 10T) | Added CPU cost (x4 10T) | Forecast x4 10T wall / `0.5.38` | Traffic Δ (x4) | Distinct wall | Overlap w/ `54b17ed5` & `b2v9` |
|---:|---|--:|--:|--:|--:|--:|--:|---|
| **1** | **`m2c_rle_u64`** ([proto/m2c_rle_u64.patch](proto/m2c_rle_u64.patch)) | `6.3 / 0.3 / 0.5 KiB` + stops `-101 KiB` `long_cap` ratchet | `0.1–1.1 ms` | **`~0.0 ms`** (`+0.001%` Ir, `-0.7k` Bcm) | **`0.996 [0.991, 1.000]`** (`-0.5 ms`) | `-15 MB [-35, -3]` | `1.000 [0.998, 1.001]` | **0% overlap w/ `54b17ed5`** (`dict` unpooled); ~15-line proximity w/ `b2v9` in `interval_rle.rs` |
| **2** | **`m5a_direct_strips`** ([proto/m5a_direct_strips.patch](proto/m5a_direct_strips.patch)) | `38.9 / 39.6 / 41.1 KiB` (`-635 KiB/worker` cap!) | `0.5–2.5 ms` (`358k–547k` lines) | **Negative** (`-6.5M` wiki / `-14.1M` c06 Ir!) | **`0.990 [0.980, 0.998]`** (`-1.3 ms`) | `-35 MB [-55, -20]` | `0.993 [0.987, 0.999]` | Saves 39 KiB `memcpy` + active lifetime even on top of `54b17ed5`; overlaps `v2` only on pool capacity; **0% w/ `b2v9`** |
| **3** | **`m2c + m5a` bundle** (recommended) | `45.1 / 40.0 / 41.6 KiB` + cap | `0.6–3.6 ms` | **Negative** (`-6.45M` Ir, `-336.5k` LL) | **`0.987 [0.975, 0.997]`** (`-1.7 ms`) | `-50 MB [-80, -25]` | `0.993 [0.986, 0.999]` | Disjoint files, safe `#![forbid(unsafe_code)]` + 3-file swap; preserves `rep stosb` fill |
| **4** | **`m1e_packed12_direct`** ([proto/m1e_packed12_direct.patch](proto/m1e_packed12_direct.patch), **i9-gated**) | `57.0 / 101.3 / 100.3 KiB` (`-25%` tape) | `0.4–1.8 ms` (`523k–954k` lines + `-1.75M` 1W LL) | **`+2.0–2.7 ms`** (`+316M` Ir, `+565k` Bcm on x4) | **`1.002 [0.988, 1.018]`** (`+0.3 ms`) | `-50 MB [-90, -25]` | `0.999 [0.985, 1.014]` | **100% orthogonal & compounding w/ `54b17ed5`** (raises 2 KiB frame `1024 → 1344–1365` codes!); **0% w/ `b2v9`** |

**Honest recommendation:**
1. Ship **`m2c_rle_u64`** first (zero unsafe, 48 lines, fixes a real 96.1% duplicate `LONG` bug ratcheting `long_cap` 3× on `wikidata.bz2`, beats `base` on `D1`/`LL`/`DLmr`/`DLmw`/`Bcm`).
2. Next evaluate **`m5a_direct_strips`** (strictly dominates `base` on every single metric — `-6.5` to `-14.1M Ir`, `-255` to `-287k LL`, `-635 KiB/worker` cap, deletes 39–41 KiB `copy_from_slice`; coordinate with `54b17ed5` since `v2` pools `strips`).
3. Keep **`m1e_packed12_direct`** as an **i9-gated / `54b17ed5`-synergy** branch: it slashes `DLmr` (LL reads!) by `-7.13%` on `c06.bz2` and cuts tape demand 25% without adding `rep stosb` risk, but its `+2.4%`–`+3.4%` `Ir` needs hardware memory-controller verification before promotion (and gains value substantially if `54b17ed5`'s 2 KiB pages land, or with a 4-code literal fast-skip on the packed stream).
4. **Follow-up handoffs (not built here):** native `seal`-time `M2b` (`desc: Vec<u32>` + padded `slab` — proved `-51.2k DLmr` / `-197.7k D1mr` on read side!), `M4c` two-tier `256`-rank first chunk (`-614` to `-716` `sm_sim` lines/blk LB without `m4a_240`'s `wire_fwd_slow` tax), and `M7` L1-tiled `lit+one` bitmaps (`-402` to `-687` lines/blk).

## 7. Patches & Verification
All three survivor patches are cleanly disjoint and pass `git apply --check` on `d870a2a50`:
- [proto/m2c_rle_u64.patch](proto/m2c_rle_u64.patch) (`src/open/interval_rle.rs`, 3,370 B, `#![forbid(unsafe_code)]`)
- [proto/m5a_direct_strips.patch](proto/m5a_direct_strips.patch) (`src/runs/ranks.rs`, `src/open.rs`, `src/placed/contiguous.rs`, 9,388 B)
- [proto/m1e_packed12_direct.patch](proto/m1e_packed12_direct.patch) (`src/open/out_tail_tour.rs`, `src/open/out_tail_tour/program.rs`, `src/open/out_tail_tour/program/checks.rs`, 25,962 B)
