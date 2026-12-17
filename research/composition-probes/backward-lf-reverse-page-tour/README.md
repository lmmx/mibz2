# Backward-LF Construction + Reverse-Indexed Deferred Tour Pages

- **Claim ID:** `decoder-composition--backward-lf-reverse-page-tour`
- **Programme:** `decoder-composition`
- **Mechanism:** `backward-lf-seq-ramp-reverse-page-tour`
- **Draws on:** `frontier/deltas/2026-12-02-open-lf-seq-wire.md` (`open-lf-seq-wire`), `docs/journal/2026-12-17-moonshots/README.md` (Rank 5), `docs/journal/2026-12-17-neon-moonshots.md` (#3), `docs/journal/2026-12-17-carbon-moonshots.md` (#2)
- **Pinned baseline (`origin/master`):** `4436c674769ec1d356b824c0f74da2a398c7b239` (v0.5.33)
- **Scope:** Standalone research prototype crate under `research/composition-probes/backward-lf-reverse-page-tour/`. Zero edits to root `src/`, root `Cargo.toml`, or workstation queue files.

## Frozen Question & Hypothesis (Frozen Before Any Timing)

On `origin/master` (v0.5.33), `OpenCells` wires its retained-row automaton in the forward (`FL`) direction (`edges[dest] = (code << bits) | j`), which requires:
1. `out.resize(n + 16, 0)` zero-fill and scattering every thin retained row's rank into 256 chunked byte queues (`OutQ16`, `construct_first_slot8`) during Pass 1 (~10% of Wikidata x4 CPU).
2. Draining `OutQ16` via scattered scalar writes into `edges[dest]` during `wire_fwd_edges` (~5% of Wikidata x4 CPU).

Earlier `open-lf-seq-wire` (`2026-12-02`) flipped `edges` to backward `LF` (`edges_lf[j] = (code << bits) | dest`), deleting `OutQ16` and `out` zero-fill and winning `15.8–20.2%` on dense Open blocks (`open_dense_rn`), but stalled at `1.003–1.072x` on sparse Open blocks due to two pre-0.5.33 bottlenecks:
1. **Backward byte-spelling math:** `WalkLf::run_4` wrote bytes right-to-left into 4 KiB slabs with extra `LONG`-word cursor math (`+8.3–10.9%` Ir).
2. **Double `records` scan & scalar MTF:** `pass1_fast` and `wire_lf_fast_narrow` scanned `records` twice, and fusing safe scalar `u128` MTF lost `6.6x` vs AVX2 `front_avx2`.

**What is new in v0.5.33:**
1. **Reverse-indexed 2-byte code pages:** v0.5.33's `out_tail_tour` (`chase_pages` + forward `spell_direct_settle` / `Program::spell`) separates pointer-chasing from byte-spelling via a compact `u16` code tape in `512`-byte (`256`-code) pages. Walking `edges_lf` backwards visits the exact same `u16` codes in exact reverse order while every dictionary word remains in normal forward byte order. Filling each 32-code quantum (`batch[lane][31 - step]`) and each page from back to front, prepending pages, and reversing `path` lets the unchanged forward speller read the exact same forward code stream with zero backward byte-spelling math and zero `inline_ra`.
2. **AVX2 8-wide sequential ramp wiring:** Because `wire_lf` writes `edges_lf[0..m]` strictly sequentially in L-order from a 3 KiB L1d cursor table (`cur_band[256]`, `cur_rv[256]`), thin runs (`w <= 16`) can be emitted as 1–2 AVX2 8-wide `_mm256_add_epi32` + `_mm256_storeu_si256` sequential ramps.
3. **Fused AVX2 MTF + Pass 1:** `runs::front_avx2` already computes `counts[a]` and emits `records: Vec<u16>`. Recording the ~3,544 thick strips (`w > 16`, `0.36%` of rows) and `thick_rows[a]` inside `front_avx2` derives `thin[a] = counts[a] - thick_rows[a]` with zero separate Pass 1 scan over `records`.

## Frozen Arms & Controls (Single Binary, Same `origin/master` Baseline)

- **`Ctrl` (exact v0.5.33 baseline):**
  - `Ctrl_open`: Shipped `out.resize(n + 16, 0)` + `construct_first_slot8` (`OutQ16` AVX2) -> `endpoint::induced` -> `wire_fwd_edges` -> `chase_pages` (8-lane forward) -> `spell_direct_settle` (forward spelling + 8 KiB local RLE1+CRC).
  - `Ctrl_worker`: Shipped `runs::front` (AVX2 MTF+RLE2) -> `Ctrl_open` (or `Segmented` fallback) -> CRC verification.
- **`A1_lf_safe` (`#![forbid(unsafe_code)]` construction + reverse-page tour):**
  - Zero `OutQ16`, zero `out` zero-fill; `pass1_fast` -> unchanged `endpoint::induced` -> `wire_lf_fast_narrow` (3 KiB L1d packed `cur_rv`, sequential stores) -> `chase_pages_rev` -> identical forward `spell_direct_settle`.
- **`A2_lf_avx2` (`A1` + AVX2 8-wide sequential ramp wiring):**
  - Replaces sequential stores in `wire_lf_fast_narrow` with AVX2 8-wide `_mm256_add_epi32` ramps (`w <= 8` in 1 store, `9..=16` in 2 stores, +16 `u32` padding on `edges_lf`).
- **`A3_fused_mtf_lf` (Fused AVX2 MTF+RLE2 -> `OpenLF` Pass 1 + `A2`):**
  - Eliminates separate `pass1_fast` by recording thick strips (`w > 16`) and `thick_rows[a]` directly inside AVX2 `runs::front`, then `endpoint::induced` -> `wire_lf_avx2` -> `chase_pages_rev` -> forward `spell_direct_settle`.
- **`A4_program_audit` (Deferred `Program` + `interval_rle::edited_length` audit):**
  - Benchmarks `chase_pages` vs `chase_pages_rev` + `Program::spell` (forward) and audits whether `interval_rle::edited_length` (which reads forward `FL` `edges[r]`) can be preserved or adapted under `edges_lf`.

## Frozen Exactness & Safety Gate (Rule 1 — Mandatory Before Any Performance Claim)

1. **Exhaustive finite columns:** Byte-exact vs `mibz2::bwt::Plain` on all $2^n$ binary ($n = 1..=8$) and $3^n$ ternary ($n = 1..=5$) columns across all marks $p \in [0, n)$ and limits `{1, 2, 3, 4, 16}`.
2. **Edge cases & stress:** Single-byte blocks, periodic/multi-cycle columns, `mark` inside thick strip, `LONG` words (`> 16 B` and `> 4096 B`), `m ∈ {255, 256, 257, 65535, 65536}`, non-injective `seq_to_unseq` fallback.
3. **Real-corpus parity:** 100% byte-for-byte and CRC-32 parity vs `mibz2::decode_block` on every block of Wikidata (`corpora/wikidata.bz2`, SHA-256 `82f65ace...`) and non-Wikidata corpora (`open_dense_rn.bz2`, `open_mid_rn.bz2`, `rust_src.bz2`, `docs_md.bz2`).
4. **Malformed-input parity:** Exact `ErrorKind` parity on `BadOrigPtr`, `BlockCrc`, `RunTooLong`, `BlockTooLong`, and truncated streams.
5. **Memory safety:** Explicit B5 preconditions and debug assertions on any `unsafe` AVX2/pointer code; zero UB.

## Frozen Kill Rule (Rule 2 — Frozen Before Any Timing)

- **Measurement protocol:** Paired interleaved wall timings (`n = 15` rounds, pinned CPU 0) on **both** `default` and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`) release builds, charging every cost including setup and fresh output memory where applicable. Measured on Wikidata (`corpora/wikidata.bz2`) and non-Wikidata corpora (`open_dense_rn.bz2`, `open_mid_rn.bz2`, `rust_src.bz2`, `docs_md.bz2`). Report median ratio, 95% bootstrap CI, win count, stage breakdown (`MTF+Pass1`, `Induce`, `Wire`, `Chase`, `Spell+RLE1+CRC`), and peak scratch bytes.
- **CLEAR (warrants queuing an i9 run behind existing work):** Rule 1 100% PASS, AND at least one arm (`A1`, `A2`, or `A3`) achieves on Wikidata (`corpora/wikidata.bz2`):
  1. `>= 25%` reduction (`ratio <= 0.75`) on the targeted `Pass1 + Wire` (or `MTF + Pass1 + Wire` for `A3`) stage time without regressing `Chase` enough to drop `Pass1 + Wire + Chase` reduction below `20%`, AND
  2. Disjointly faster paid total worker wall (`95% CI_hi < 0.96`, i.e., `>= 4%` whole-worker speedup, or `>= 5%` on `Open` construction+tour+spell) on **BOTH** `default` AND `JCC-32B` builds, AND
  3. Non-regressing on non-Wikidata corpora (`CI_lo <= 1.02` on `rust_src`/`docs_md` and preserving/improving the dense-Open win on `open_dense_rn`), AND
  4. Peak per-worker scratch `<= 1.00x` `Ctrl`.
- **KILL (stops the idea; no i9 run registered):** If after pricing `A1`, `A2` (AVX2 ramps), and `A3` (fused AVX2 MTF+Pass1):
  - Targeted `Pass1 + Wire` (or `MTF + Pass1 + Wire`) cut is `< 25%` on Wikidata, **OR**
  - Paid total worker wall on Wikidata fails `CI_hi < 0.96` on **either** `default` or `JCC-32B` build, **OR**
  - Reverse-page capture slows `Chase` enough to erase the `OutQ16` deletion gain, **OR**
  - Peak scratch exceeds `1.00x` `Ctrl` without an offsetting memory-neutral path.

## Cross-Session Construction Composability Plan

Explicitly evaluate and report whether backward-LF construction makes:
- **Session 3** (construction without placeholder pieces or word copying in `endpoint::induced`) easier or harder to combine, and
- **Session 4** (merge unsplit runs before construction) easier or harder to combine.

---

## Append-Only Investigation Log & Results

### Pins & Environment
- **Base `origin/master`:** `4436c674769ec1d356b824c0f74da2a398c7b239` (v0.5.33)
- **Frozen contract commit:** `b8a26e2bb`
- **Verified probe commit:** `f0541b1db`
- **Hardware (VM diagnostic only, not physical i9-10900K):** 4-vCPU Intel Xeon @ 2.30 GHz (AVX2, BMI1/2, PCLMULQDQ, 45 MiB L3), pinned CPU 0 (`taskset -c 0`), Linux `CLOCK_THREAD_CPUTIME_ID` (immune to sibling peer vCPU preemption) alongside wall time.
- **Builds:** `default` (`cargo build --release`) and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`).

### Rule 1 Exactness & Safety Gate: **100% PASS**
- Exhaustive binary `n = 1..=8` × all marks × 5 limits (`1, 2, 3, 4, 16`) × 2 wire modes: **35,860 / 35,860** byte-exact vs `mibz2::bwt::Plain`.
- Exhaustive ternary `n = 1..=5` × all marks × 3 limits (`1, 2, 16`) × 2 wire modes: **9,846 / 9,846** byte-exact.
- Edge cases + 60 seeded random columns + non-injective record fallback: **301 / 301** byte-exact.
- Real-corpus parity across **578 / 578** blocks (`292` Open, `286` Segmented) across `wikidata.bz2` (431 blocks, SHA-256 verified), `open_dense_rn.bz2` (13), `open_mid_rn.bz2` (17), `open_low_rn.bz2` (15), `open_low_rn_runts.bz2` (32), `rust_src.bz2` (34), `docs_md.bz2` (36): **100% byte- and CRC-32-exact** across `A1_lf_safe`, `A2_lf_avx2`, `A3_fused_mtf`, and `A3_fused_opt`.
- Malformed-input `ErrorKind` parity (`BadOrigPtr`, `BlockCrc`, `BlockTooLong`, `RunTooLong`): **4 / 4** exact parity.

### Rule 2 Paired Benchmarks (`n = 15` rounds, `CLOCK_THREAD_CPUTIME_ID` median & 95% bootstrap CI; raw logs in `results/bench_{default,jcc}.txt` and `results/audit.txt`)

| Corpus (Open/Total) | Mode | Build | `Ctrl` (v0.5.33) | `A1_lf_safe` | `A2_lf_avx2` | `A3_fused_mtf` | `A3_fused_opt` (`n=11`) |
|---|---|---|---:|---:|---:|---:|---:|
| `wikidata.bz2` (233/431, 209.7 MB) | `REUSE_OUT` | `default` | `446.16 ms` | `1.2255 [1.177, 1.243]` (1/15) | `1.1394 [1.086, 1.156]` (1/15) | `1.0753 [1.046, 1.093]` (2/15) | `1.0484 [1.027, 1.063]` (0/11) |
| `wikidata.bz2` (233/431, 209.7 MB) | `FRESH_OUT` | `default` | `448.26 ms` | `1.2182 [1.207, 1.253]` (0/15) | `1.1380 [1.122, 1.171]` (0/15) | `1.0873 [1.079, 1.110]` (0/15) | — |
| `wikidata.bz2` (233/431, 209.7 MB) | `REUSE_OUT` | `JCC-32B` | `409.28 ms` | `1.1945 [1.185, 1.221]` (0/15) | `1.1317 [1.121, 1.151]` (0/15) | `1.0783 [1.069, 1.095]` (1/15) | `1.0293 [0.999, 1.065]` (3/11) |
| `wikidata.bz2` (233/431, 209.7 MB) | `FRESH_OUT` | `JCC-32B` | `419.88 ms` | `1.1856 [1.121, 1.201]` (2/15) | `1.1255 [1.107, 1.132]` (1/15) | `1.0681 [1.047, 1.117]` (1/15) | — |
| `open_dense_rn.bz2` (12/13, 10.8 MB) | `REUSE_OUT` | `default` | `31.45 ms` | `1.1043 [1.085, 1.111]` (1/15) | `1.0104 [0.995, 1.020]` (4/15) | **`0.9170 [0.911, 0.930]` (15/15)** | **`0.9159 [0.902, 0.943]` (11/11)** |
| `open_dense_rn.bz2` (12/13, 10.8 MB) | `FRESH_OUT` | `default` | `32.77 ms` | `1.0922 [1.057, 1.108]` (2/15) | `1.0005 [0.976, 1.031]` (7/15) | **`0.9296 [0.914, 0.945]` (13/15)** | — |
| `open_dense_rn.bz2` (12/13, 10.8 MB) | `REUSE_OUT` | `JCC-32B` | `28.20 ms` | `1.0818 [1.064, 1.089]` (0/15) | `1.0284 [1.006, 1.040]` (3/15) | **`0.9349 [0.926, 0.949]` (15/15)** | **`0.9433 [0.905, 0.959]` (11/11)** |
| `open_dense_rn.bz2` (12/13, 10.8 MB) | `FRESH_OUT` | `JCC-32B` | `28.07 ms` | `1.0850 [1.066, 1.107]` (0/15) | `1.0234 [1.010, 1.042]` (3/15) | **`0.9343 [0.923, 0.946]` (14/15)** | — |
| `open_mid_rn.bz2` (16/17, 14.4 MB) | `REUSE_OUT` | `default` | `33.47 ms` | `1.3017 [1.273, 1.343]` (0/15) | `1.2072 [1.162, 1.241]` (0/15) | `1.0991 [1.085, 1.117]` (0/15) | — |
| `open_mid_rn.bz2` (16/17, 14.4 MB) | `REUSE_OUT` | `JCC-32B` | `30.34 ms` | `1.3721 [1.347, 1.398]` (0/15) | `1.3012 [1.279, 1.309]` (0/15) | `1.0766 [1.048, 1.100]` (0/15) | — |
| `open_low_rn.bz2` (15/15, 14.4 MB) | `REUSE_OUT` | `default` | `19.89 ms` | `1.3115 [1.292, 1.318]` (0/15) | `1.2198 [1.197, 1.229]` (0/15) | `1.1499 [1.140, 1.163]` (0/15) | — |
| `open_low_rn.bz2` (15/15, 14.4 MB) | `REUSE_OUT` | `JCC-32B` | `18.49 ms` | `1.2469 [1.215, 1.264]` (1/15) | `1.1854 [1.151, 1.215]` (1/15) | `1.1158 [1.089, 1.139]` (3/15) | — |
| `rust_src.bz2` (0/34, 36.3 MB) | `REUSE_OUT` | `default` | `171.94 ms` | `1.0349 [1.016, 1.122]` (2/15) | `1.0429 [0.999, 1.145]` (4/15) | `1.2650*` (out-of-tree double MTF) | — |
| `rust_src.bz2` (0/34, 36.3 MB) | `REUSE_OUT` | `JCC-32B` | `167.31 ms` | `1.0539 [0.983, 1.119]` (6/15) | `0.9866 [0.956, 1.065]` (9/15) | `1.2410*` (out-of-tree double MTF) | — |
| `docs_md.bz2` (0/36, 31.7 MB) | `REUSE_OUT` | `default` | `221.12 ms` | `1.0086 [0.971, 1.039]` (6/15) | `1.0353 [0.997, 1.057]` (4/15) | `1.4492*` (out-of-tree double MTF) | — |
| `docs_md.bz2` (0/36, 31.7 MB) | `REUSE_OUT` | `JCC-32B` | `187.39 ms` | `1.0099 [0.992, 1.016]` (5/15) | `1.0356 [1.008, 1.078]` (3/15) | `1.4273*` (out-of-tree double MTF) | — |

*\*Note: On 0%-Open `rust_src`/`docs_md`, `A3`'s overhead is an artifact of `mibz2::runs::Runs` having private fields out-of-tree (forcing a second `runs::front` call on declined blocks); in-tree it would be `~1.00x`.*

### A4 Chase Audit & Band-Crossing Census (`results/audit.txt`)
- **Reverse-page chase (`chase_pages_rev`) is 8% FASTER than forward chase (`chase_pages_fwd`)** on Wikidata:
  - `default`: `chase_fwd = 47.81 ms` vs `chase_rev = 43.90 ms` (**`0.9182x`**)
  - `JCC-32B`: `chase_fwd = 50.26 ms` vs `chase_rev = 46.18 ms` (**`0.9188x`**)
  - `open_dense_rn`: `0.8042x` (`default`), `0.9557x` (`JCC-32B`)
  - Prepending pages (`next_page.push(hpage); seg_head[part] = p`) eliminates `seg_tail` and the `tpage == NONE_PAGE` branch. Thus v0.5.33's reverse-indexed 2-byte code tape **completely eliminated** the backward byte-spelling penalty that blocked `open-lf-seq-wire` in December.
- **Why Backward-LF STILL loses on Wikidata (`1.029–1.226x`) despite faster chase:**
  1. **Band-crossing branch mispredicts in L-order wiring:** Wikidata has `14,386,587` thin runs and **`782,155` band crossings (`5.44%` of thin runs)** plus `755,021` thick strips (`5.0%` of runs). Shipped v0.5.33 `OutQ16` (`process_chunk_slot8_avx2`) scatters in L-order with `< 0.5%` chunk spills (once per 256 ranks) and then `wire_fwd_edges` iterates **by band** with zero band-crossing branches. By contrast, `wire_lf` must scan all `15.1M` runs in L-order and branch on both `w <= 16` (`5.0%`) and `rv >= w_hi` (`5.44%`), costing `79–87 ms` even with branchless 2×32B AVX2 ramps and inlined band advance (`A3_fused_opt`).
  2. **Dense-Open regime confirmation:** On `open_dense_rn`, band crossings drop 8.6× to **`0.63%`** (`10,453 / 1,653,816` thin runs) and thick runs drop to `0.85%`, while `Ctrl` pays its `within_cap` pre-scan (`Pass 0`), so `A3_fused_mtf` / `A3_fused_opt` win `11/11`–`15/15` (`0.911–0.943x`).
  3. **Deferred `Program` (`interval_rle::edited_length`) incompatibility:** In v0.5.33 `decode_parallel`, `Program::capture` calls `interval_rle::edited_length` before `chase_pages` to find RLE1 quartets and compute the exact post-RLE1 block length `end` for direct whole-output placement. `edited_length` binary-searches `J(a,1) -> J(a,2) -> J(a,3)` using `edges[r]` in **forward `FL`** direction (`cmp2_single_hop`/`cmp3_single_hop`). Under `edges_lf`, `edges[j]` is indexed by L-order `j` and points backward (`LF(j)`), so `edited_length` cannot run on `edges_lf` without rebuilding a forward lookup over `bands`.

### Verdict Against Frozen Rule 2
- **KILLED (decisive STOP on Wikidata; no i9 run registered).**
- All four arms (`A1_lf_safe`, `A2_lf_avx2`, `A3_fused_mtf`, `A3_fused_opt`) fail the frozen Wikidata gate (`CI_hi < 0.96` on both `default` and `JCC-32B`), landing at `1.048x` (`default`) and `1.029x` (`JCC-32B`) even at the strongest fused+AVX2+inlined arm (`A3_fused_opt`).

### Composability with Sessions 3 & 4
- **Session 3 (No placeholder pieces or word copying in `endpoint::induced`):** **Neutral/orthogonal on `endpoint::induced`, net NEGATIVE to combine on Wikidata.** `endpoint::induced` takes `(strips, ns, n, thin)` and emits forward-order `(bands, cursors, inline16, lens, spelling)` unchanged under backward-LF, so Session 3 does not depend on `FL` vs `LF`. However, combining Session 3 with backward-LF adds `+3–5%` wiring/MTF-fusion regression on Wikidata and breaks `interval_rle::edited_length` for `decode_parallel`. Session 3 should compose with forward `FL` (`OutQ16` + `wire_fwd_edges`).
- **Session 4 (Merge unsplit runs before construction):** **HARDER to combine, and Session 4 favors forward `FL` over backward `LF`.** Session 4's pre-construction fanout-1 filter requires `counts`/`F`-bucket boundaries before classifying thin vs thick runs, which breaks `A3`'s single-pass MTF+Pass1 fusion. Meanwhile, Session 4's `38.7%` cut in retained `m` shrinks `OutQ16` traffic by `38.7%` too (making forward `OutQ16` + band-ordered `wire_fwd_edges` even cheaper) while preserving `interval_rle::edited_length`.

### What Could Still Be Wrong
- Single-threaded VM measurement (`4-vCPU Xeon`, `45 MiB L3`) does not measure 10-core/20-thread L3 contention on the i9-10900K (where deleting `OutQ16`'s 256-bucket write streams could marginally improve L2/L3 write-miss pressure at high thread counts; however, v0.5.33 `OutQ16` lives inside `out` and `A3_fused_opt` already loses `+3–5%` CPU at 1T on Wikidata and breaks `interval_rle::edited_length` in `decode_parallel`).
- `A3_fused_mtf` could avoid `pos`/`p_orig` per-run checks by batching `NO_MARK` per 64-symbol word (recovering ~10–15 ms of its `+35 ms` `MTF+P1` overhead), which would at best bring `A3_fused_opt` near parity (`~1.00x`) on Wikidata — still far short of the `>= 25%` construction+wiring cut and `CI_hi < 0.96` gate, and still blocked by `interval_rle::edited_length` on `decode_parallel`.
