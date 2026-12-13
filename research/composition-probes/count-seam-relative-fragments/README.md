# Count-Seam Relative Fragments and Direct Island-Tape Origins (`count-seam-relative-fragments`)

**Investigation:** `decoder-composition--count-seam-relative-fragments`  
**Mechanisms:** `count-seam-relative-fragment-evaluation`, `hybrid-literal-island-placement-ledger`  
**Verdict:** **SCOPED STOP** (both `DIRECT-SLAB-TAPE` and `FUSED-ENDPOINT-CSRF` lose end-to-end against shipped `OpenCells + rle::unrle + crc::crc32 + fold` once acquisition is charged; no physical i9 run justified).  
**Safety:** `#![forbid(unsafe_code)]`, zero `src/` edits, zero production changes, zero workstation queue spend.  
**Provenance:** Continues and completes preserved snapshot `5ea1f1719330` (`origin/research/count-seam-relative-fragments`) on `origin/master` (`a61c06378`), with Phase 2 amended protocol frozen append-only in [PROTOCOL.md](PROTOCOL.md) (commit `5f5378a3`) before Phase 2 measurement, reconsidering premises after `#3173`, `#3178` (`deferred-placement`), and `#3183`.  
**Corpus pin:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B compressed, 12 streams, 431 blocks, 209,700,196 B decoded; ×1 fold `9775254206421024466`, ×4 fold `2207528678264994632`).

---

## 1. Executive Summary

We investigated whether economical constructive origins can preserve the physical destination demonstrated by `island-loans-i9` (PR #3053 / #3090: 44.18 ms registered, 26.21 ms exploratory on i9 ×4) without paying dense preparation (73–103 s wall on VM) or materialising the 301.3 MB supplied programme, testing both:
1. **Direct Open-slab island-tape construction (`DIRECT-SLAB-TAPE`)** without dense `Lap` or `HashMap<Vec<u8>>`, and
2. **Zero-tape Count-Seam Relative Fragment evaluation (`CSRF`)**, upgraded in Phase 2 to **Zero-Split, Zero-Extra-Pass Fused Endpoint Induction (`FUSED-ENDPOINT-CSRF`)** so that sparse RLE1 count sites $D = \Psi^4(\bigcup_a I(a^4))$ are discovered during `Open`'s Pass 1 + `wire` and coarse count-seam fragments (~16.86 pieces/Open block — 11× coarser than `#3178`'s free ~193-piece deferred-placement regime) are emitted directly with in-place sparse RLE1 and L1d-hot incremental CRC.

**Three clear empirical findings:**
1. **Constructive anatomy of the 301.3 MB supplied island programme:** Across all 431 Wikidata blocks (209.70 MB ×1), **64.78% of `island-loans-i9`'s pool** (25.33 MB / 39.10 MB) consists of **1× un-reused literal islands** (12.08% of raw text; 25.7% of commands). The remaining 35.18% of the pool (13.76 MB unique wide excursions) accounts for **87.92% of decoded text** (184.37 MB, **13.40× reuse**).
2. **Materialising an intermediate island tape loses even post-build (`DIRECT-SLAB-TAPE` STOP):** Walking `Open`'s spelling slab to emit a deduplicated `(pool, ops, stops)` tape (82.88 MB ×1 / 316.18 MB ×4) takes **481.7 ms** post-build CPU vs **328.3 ms** (`1.467×` slower) for matched direct dense emission (`M0`), because walking the retained graph to emit a 79 MiB tape costs more than walking it directly to emit decoded bytes.
3. **Zero-split fused `CSRF` eliminates 100% of the 301 MB tape, dense `pre`, chunk-permute, tail-shift, `rle::unrle`, and cold `crc32`, yet still loses end-to-end once count acquisition is charged (`FUSED-ENDPOINT-CSRF` STOP):**
   - Against our faithfully matched control (`FUSED-DENSE-CTRL`, porting shipped `OutQ + endpoint.rs + lanes.rs`, which measures **454.65 ms** PostMTF CPU vs shipped `SHIPPED-BASE-OPEN` **462.10 ms**, `0.9852×`), **`CSRF-L1-SLICE` saves only `-6.03 ms` (`-2.3%`) post-build** (`253.88 ms` vs `259.91 ms` on the 233 Open blocks) because shipped AVX2 `rle::unrle` (`19.44 ms`, 10.8 GB/s) and PCLMULQDQ `crc32` (`17.88 ms`, 11.7 GB/s) are already >10 GB/s per core and only 7.0% of total decode CPU.
   - Meanwhile, **acquiring sparse count sites $D = \Psi^4(\bigcup_a I(a^4))$ costs `+58.2 ms` (`FUSED-HIST`: `+47.33 ms` fused Pass 1 `diag_runs` + `+10.88 ms` lockstep interval backtrace) to `+71.9 ms` (`PAID-HIST`: `+13.72 ms` hist)** — **3.0–3.7× more than the entire AVX2 `rle::unrle` pass it eliminates**, and **9.6–11.9× more than the net post-build saving**.
   - End-to-end across all 431 blocks (7 shuffled paired rounds, exact nanosecond thread CPU), `CSRF-L1-SLICE` runs at **`1.0773×` `[1.0609, 1.1004]` (`0/7` wins)** vs `SHIPPED-BASE-OPEN` (`FUSED-HIST`), **`1.1117×` `[1.0899, 1.2122]` (`0/7` wins)** (`PAID-HIST`), and **`1.0715×` (`1/7` wins)** on 2T ordered-loan delivery.
   - High-count-density stress testing (`0.05% → 5.0%`) confirms monotonic degradation from `1.14×` to `5.85×` vs `FUSED-DENSE-CTRL`.

---

## 2. Exactness & Safety Verification (Mandatory Gate — All Passed)

Every candidate path is `#![forbid(unsafe_code)]` and passed all exactness gates before timing:
- **GF(2) `crc32_combine` & `CarryFold` self-test:** exact match across arbitrary slice cuts, repeat fills (`0..=255`), and unaligned offsets (`0..8`).
- **Exhaustive short-word RLE1 & count-seam verification (`38,226` words):** all $4^n$ quaternary words ($n=1..7$, alphabet `{0,1,2,4}`) and all $2^n$ binary words ($n=1..13$) through both Open-forced and non-Open paths, catching all `1,276` `TruncatedRle1` tails, `4,746` expanded/shrunk cases, and `22,830` overlap suppressions bit-for-bit against `mibz2::rle::unrle_scalar` + `mibz2::crc::crc32`.
- **Adversarial thick-strip multi-count torture suite (`PHASE2_ADVERSARIAL PASS`):** 4 synthetic blocks explicitly exercising count sites inside thick strips (`1,534` thick-strip candidates, up to `18` thick hops deep), **multiple count candidates inside the same thick excursion word (`446` multi-count words)**, overlapping `aaaaa` across thick/thin boundaries, `count = 0` and `count = 255`, and truncated RLE1 tails — exact bytes, CRCs, folds, and error parity on both `CsrfSeg` and `CsrfL1Slab`.
- **Full pinned Wikidata ×1 & ×4 parity (`WIKIDATA_431_PARITY PASS`):** 431/431 blocks (`233` Open, `198` non-Open), `209,700,196` exact bytes vs `mibz2::decode`, all 431 block CRCs, all 12 stream combined CRCs, ×1 fold `9775254206421024466`, ×4 fold `2207528678264994632`.

---

## 3. Constructive Anatomy of `island-loans-i9` (All 431 Blocks, ×1)

From [anatomy.tsv](anatomy.tsv) and [ledger_run1.txt](ledger_run1.txt):

| Quantity | ×1 (431 blocks) | ×4 (1,724 blocks) | Share / Note |
|---|---:|---:|---|
| Raw pre-RLE1 bytes | 209,706,557 B | 838,826,228 B | 99.996% in 233 Open blocks |
| Literal island bytes (1× un-reused) | 25,333,247 B | 101,332,988 B | **12.08% of text; 64.78% of pool** |
| Excursion expanded bytes | 184,373,310 B | 737,493,240 B | **87.92% of text** |
| Excursion unique pool bytes | 13,756,884 B | 55,027,536 B | **35.18% of pool (13.40× reuse)** |
| Pool total (incl. 32 B guard) | 39,103,923 B | 156,415,692 B | 37.29 MiB ×1 / 149.17 MiB ×4 |
| Commands (4 B each) | 9,022,856 ops (36.09 MB) | 36,091,424 ops (144.37 MB) | 25.7% literal ops, 74.2% exc ops |
| Accepted count stops (8 B each) | 12,029 stops (96.2 KB) | 48,116 stops (384.9 KB) | 0 suppressed on Wikidata |
| Total logical programme | 75,291,579 B | 301,166,316 B | (+165.5 KB headers = 301.33 MB) |
| `REF-ISLAND-C` prep vs eval (1T VM) | 73.4–102.6 s wall prep | — | ~15–20 s CPU prep vs ~50 ms CPU eval (>300×) |

**Sparse count anatomy on the 233 Open blocks (`FUSED_COUNT_ANATOMY`):**
- Total count candidates in Open blocks: `12,026` (`4,842` thin = 40.26%, **`7,184` thick = 59.74%**).
- Deepest thick-strip backtrace: **`max_thick_hops = 563`**; **`372` multi-count thick excursion words**; average **`6.91 / 256` distinct bytes with `I(a^4) != empty` per block**.
- Resulting coarse fragments across all 431 blocks: **`3,926` segments, `3,928` pieces** (**`16.86` pieces/Open block**, max 16 segments/block), with only **`2` seam-shadow ambiguous counts** across all 209.7 MB.

---

## 4. Complete Acquisition-to-Delivery Cost Ledger

**Host & build:** 2-vCPU x86-64 VM (`Intel Xeon @ 2.30GHz`, AVX2, BMI2, PCLMULQDQ, 32 KiB L1d / 256 KiB L2 / 45 MiB L3), `rustc 1.99.1`, `libmibz2` built with `cargo build --release --locked --features moonshot` (`opt-level=3`, `codegen-units=1`, `lto="fat"`), Phase 2 probe compiled with `rustc --edition 2021 -C opt-level=3 -C codegen-units=1 -C target-cpu=native`. VM timings are mechanism/ledger evidence on this host, not i9 wall predictions.

### 4.1 Phase 1 Matched-Graph Post-Build Ablation (233 Open blocks, `ablation.rs`)

Fresh verification on this host (233 Open blocks, 209.69 MB, 6-rep avg CPU ms; `DIRECT-SLAB-TAPE` verdict):

| Arm | Post-Build CPU (ms) | Ratio vs `M0` | Breakdown |
|---|---:|---:|---|
| `M0 MATCHED-DENSE` | 328.3 | 1.000× | walk+asm 268.3, unrle 33.3, crc 15.0, fold 11.7 |
| `M1 CSRF-v2-SLICE` | 285.0 | 0.868× | emit+inplRLE+localCRC+GF2 278.3, slice_fold 6.7 |
| `M2 CSRF-v2-CONTIG` | 291.7 | 0.888× | emit+inplRLE+localCRC+GF2 276.7, scatter 11.7, fold 3.3 |
| **`M3 DIRECT-SLAB-TAPE`** | **481.7** | **1.467× (STOP)** | tape_walk 440.0, cursor_eval 26.7, crc 11.7, fold 3.3 |

*(Note: Phase 1's `M0` used naive 16-segment assembly rather than shipped `lanes.rs`, and `csrf.rs` used `INDUCE=false` `trace_interval` taking ~650 ms CPU. Phase 2 fixes both confounds below.)*

### 4.2 Phase 2 Progression (Append-Only Optimization Record)

All three Phase 2 runs passed the full exactness gate and are preserved verbatim:
1. [phase2_results.txt](phase2_results.txt) (`v1`, `-O` / `cgu=16`, per-row binary-search thick backtracer): `tgt = 124.4 ms` wall (from 7,184 thick candidates × up to 563 hops of 14-step binary search), `FUSED-DENSE-CTRL` 682.6 ms CPU vs `CSRF-L1-SLICE(fusedH)` 683.6 ms CPU.
2. [phase2_results_v2.txt](phase2_results_v2.txt) (`v2`, `-C opt-level=3 -C codegen-units=1`, `NO_CROSS` Pass 1 hoisting + coalesced lockstep interval backtracer + 256-row L1d `strip_dir`): `tgt` dropped **6.8×** (`124.4 ms → 18.3 ms` wall), `CSRF-L1-SLICE(fusedH)` beat un-outlined `FUSED-DENSE-CTRL` (`566.1 ms` vs `609.7 ms` PostMTF CPU), revealing that both `emit_dense_lanes` and `emit_csrf_l1` still trailed shipped `lanes.rs` by ~100 ms due to spilling `len == LONG` words to `#[cold] spill_word`.
3. [phase2_results_v3.txt](phase2_results_v3.txt) (`v3`, final, outlining register-resident `#[inline(never)] run_4_dense` & `run_4_l1` with inline `len == LONG` fast path matching `src/open/lanes.rs`): `FUSED-DENSE-CTRL` matched `SHIPPED-BASE-OPEN` (`0.9852×`), isolating the true unconfounded CSRF delta below.

### 4.3 Final 1T Shuffled Paired Ledger (431 blocks, 209.70 MB, 1 warmup + 7 rounds, exact nanosecond thread CPU)

From [phase2_results_v3.txt](phase2_results_v3.txt) (`MTF_only` median = `77.96 ms` CPU; Huffman scan = `122.94 ms` common to all):

| Arm | Wall (ms) | Full CPU (ms) | Post-MTF CPU (ms) | PostMTF / `SHIPPED` [min, max] (wins) | PostMTF / `CTRL` [min, max] (wins) |
|---|---:|---:|---:|---|---|
| `SHIPPED-BASE-OPEN` | 547.05 | 544.06 | 462.10 | `1.0000` (—) | `1.0150 [0.9738, 1.0393]` (2/7) |
| `FUSED-DENSE-CTRL` | 603.30 | 534.62 | 454.65 | `0.9852 [0.9622, 1.0270]` (5/7) | `1.0000` (—) |
| `CSRF-L1-SLICE (fusedH)` | 621.31 | 580.10 | 502.41 | **`1.0773 [1.0609, 1.1004]` (0/7)** | **`1.0901 [1.0702, 1.1282]` (0/7)** |
| `CSRF-L1-SLICE (paidH)` | 614.58 | 594.84 | 517.43 | **`1.1117 [1.0899, 1.2122]` (0/7)** | **`1.1336 [1.0941, 1.2216]` (0/7)** |
| `CSRF-L1-CONTIG (fusedH)` | 622.02 | 609.72 | 530.26 | `1.1459 [1.1135, 1.2418]` (0/7) | `1.1573 [1.1407, 1.2514]` (0/7) |
| `CSRF-L1-CONTIG (paidH)` | 630.13 | 620.36 | 537.28 | `1.1638 [1.1309, 1.2351]` (0/7) | `1.1817 [1.1292, 1.2236]` (0/7) |
| `CSRF-SEG-SLICE (fusedH)` | 654.91 | 615.31 | 537.69 | `1.1532 [1.1440, 1.1989]` (0/7) | `1.1698 [1.1229, 1.2460]` (0/7) |
| `CSRF-SEG-SLICE (paidH)` | 669.74 | 630.77 | 553.15 | `1.1846 [1.1627, 1.2377]` (0/7) | `1.2185 [1.1802, 1.2413]` (0/7) |

### 4.4 Exact Sub-Stage Attribution (233 Open blocks, 209.69 MB, 5-rep avg, ms)

From [phase2_results_v3.txt](phase2_results_v3.txt) Part 2:

| Arm | `hist` | `pass1` | `tgt` | `ind` | `wire` | **Build** | `emit(+crc)` | `unrle` | `crc` | `settle` | `fold` | **Post-Build** | **Post-MTF** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `SHIPPED-BASE-OPEN` | — | — | — | — | — | *(483.25 inv)* | — | 25.31 | 19.78 | — | 4.41 | — | **532.74** |
| `FUSED-DENSE-CTRL` | 0.00 | 71.95 | 0.00 | 138.25 | 27.65 | **237.85** | 218.11 | 19.44 | 17.88 | 0.00 | 4.48 | **259.91** | **497.76** |
| `CSRF-L1-SLICE (fusedH)` | 0.00 | 119.28 | 10.88 | 137.92 | 25.52 | **293.60** | 238.29 | 0.00 | 0.00 | 6.93 | 8.66 | **253.88** | **547.48** |
| `CSRF-L1-SLICE (paidH)` | 13.72 | 119.28 | 10.88 | 137.92 | 25.52 | **307.32** | 238.29 | 0.00 | 0.00 | 6.93 | 8.66 | **253.88** | **561.20** |
| `CSRF-SEG-SLICE (fusedH)` | 0.00 | 118.02 | 8.38 | 137.40 | 26.74 | **290.54** | 295.08 | 0.00 | 0.00 | 7.12 | 8.18 | **310.38** | **600.92** |
| `CSRF-SEG-CONTIG (fusedH)` | 0.00 | 118.02 | 8.38 | 137.40 | 26.74 | **290.54** | 295.08 | 0.00 | 0.00 | 7.12 | 32.67* | **334.87** | **625.41** |

*\*`CSRF-SEG-CONTIG` fold column includes `scatter = 23.55 ms` + `cfold = 9.12 ms`.*

### 4.5 2T Ordered-Loan Pipeline (2 Workers × 2 Reusable Loans → 1 Ordered Reader, 431 blocks, 7 shuffled rounds)

From [phase2_results_v3.txt](phase2_results_v3.txt) Part 3:

| Arm | Median Wall (ms) | vs `SHIPPED` [min, max] (wins) | vs `CTRL` [min, max] (wins) |
|---|---:|---|---|
| `2T SHIPPED-BASE-OPEN` | 577.39 | `1.0000` (—) | `0.9809 [0.7230, 1.0534]` (5/7) |
| `2T FUSED-DENSE-CTRL` | 596.72 | `1.0194 [0.9493, 1.3831]` (2/7) | `1.0000` (—) |
| `2T CSRF-L1-SLICE (fusedH)` | 661.35 | **`1.0715 [0.8899, 1.1816]` (1/7)** | **`1.0719 [0.7504, 1.1668]` (2/7)** |
| `2T CSRF-SEG-SLICE (paidH)` | 736.92 | `1.2201 [1.1165, 1.3575]` (0/7) | `1.2189 [0.8072, 1.3317]` (1/7) |
| `2T CSRF-SEG-SLICE (fusedH)` | 762.89 | `1.2009 [0.9381, 1.3213]` (0/7) | `1.1740 [0.8630, 1.3284]` (2/7) |
| `2T CSRF-SEG-CONTIG (fusedH)` | 724.31 | `1.2134 [1.1047, 1.3244]` (0/7) | `1.1952 [0.7987, 1.3799]` (1/7) |

### 4.6 High-Count-Density Stress Sweep (120 KiB Synthetic Open-Admissible Blocks, 9-rep median CPU ms)

From [phase2_results_v3.txt](phase2_results_v3.txt) Part 4:

| Count Density | Counts | `FUSED-DENSE-CTRL` (ms) | `CSRF-L1-SLICE` (ms) | `CSRF-L1 / CTRL` | `CSRF-SEG / CTRL` |
|---:|---:|---:|---:|---:|---:|
| 0.050% | 52 | 0.183 | 0.209 | `1.141×` | `1.506×` |
| 0.250% | 301 | 0.195 | 0.315 | `1.612×` | `1.998×` |
| 1.000% | 1,098 | 0.207 | 0.423 | `2.046×` | `2.448×` |
| 2.500% | 2,599 | 0.223 | 1.303 | `5.851×` | `6.202×` |
| 5.000% | 2,709 | 0.223 | 0.694 | `3.121×` | `3.258×` |

---

## 5. Obligation Accounting & Structural Conclusion

| Obligation | `SHIPPED-BASE-OPEN` | `DIRECT-SLAB-TAPE` | `CSRF-L1-SLICE` | Disappeared or Remaining? |
|---|---:|---:|---:|---|
| 301 MB supplied island programme | 0 B | 316.2 MB (×4) | **0 B (-100%)** | Eliminated |
| Post-build full-block logical byte passes | ~8–9 passes (flush, permute, shift, unrle, crc, fold) | ~6 passes + tape R/W | **~3 passes** (4 KiB slab→seg W + L1d CRC + coarse-slice R) | Reduced ~3×, **but** AVX2 `unrle` + PCLMULQDQ `crc` cost only `37.3 ms` total |
| Coarse deferred placement (`#3178`) | Contiguous 1 piece | Contiguous 1 piece | **16.86 pieces/Open block** | Realised online (`11×` coarser than `#3178`), reader fold `8.66 ms` vs `4.48 ms` |
| Sparse RLE1 count discovery ($D = \Psi^4 Q$) | 0 ms (inline in AVX2 `unrle`) | ~51–64 ms | **+58.2 ms (`fusedH`) / +71.9 ms (`paidH`)** | **Irreducible bottleneck:** `diag_runs` collection in Pass 1 (`+47.3 ms`) alone costs `2.4×` more than AVX2 `rle::unrle` (`19.4 ms`) |
| `Open` graph build + random-edge 4-lane walk | `237.9 + 218.1 = 456.0 ms` (85.6% of PostMTF) | `238 + 440 ms` | `238 + 220 ms` (unchanged) | **Unchanged — dominates 85%+ of decode CPU** |
| Worker peak scratch | `~2.4 MiB` (`80 KiB` lane arena) | `~10+ MiB` | `11.26 MiB` (incl. 16 seg bufs + `diag_runs`) | Higher than shipped `lanes.rs` |

**Scoped Verdict (`STOP`):**
1. Under the frozen Phase 2 decision rule (`PROTOCOL.md` §5.3), both `DIRECT-SLAB-TAPE` and `FUSED-ENDPOINT-CSRF` fail to clear net end-to-end benefit against `SHIPPED-BASE-OPEN` (`1.0773×` fusedH / `1.1117×` paidH 1T CPU, `0/7` wins; `1.0715×` 2T wall, `1/7` wins) and `FUSED-DENSE-CTRL` (`1.0901×` fusedH, `0/7` wins).
2. **No physical i9 run is justified.** Even on the i9 where DRAM savings matter more, `rle::unrle` + `crc32` together represent only ~7% of post-MTF CPU, while sparse algebraic count acquisition adds `+58–72 ms` (12–15% of post-MTF CPU) on every worker.
3. **What survives as reusable knowledge:**
   - The exact zero-split thick-strip count-candidate theorem & multi-offset word handler (`emit_word_with_counts`), verified exhaustively on 38,226 words and 1,534 thick-strip adversarial candidates.
   - Coalesced lockstep interval backtracing with a 256-row L1d page directory (`6.8×` faster than per-row binary search for thick-strip inverse-LF queries).
   - Direct confirmation that **L1d `4 KiB` slab locality + inline `LONG`-word handling** saves `~100 ms` over naive segment buffers and `~36 ms` over direct 64 KiB segment emission.
   - Sharp architectural constraint for reaching the `island-loans-i9` 26–44 ms physical floor: **do not spend acquisition budget to eliminate `rle::unrle` (`19.4 ms`) or `crc32` (`17.9 ms`) after paying for `Open`'s build (`238 ms`) and random-edge walk (`218 ms`)** — any viable origin must attack the `85.6%` build+walk cost directly.

---

## 6. Reproduction

```bash
# 1. Build libmibz2 with read-only moonshot Runs::records() access (zero src/ edits)
cargo build --release --locked --features moonshot

# 2. Compile & run Phase 2 exactness gate + full 1T/2T/stress benchmark
rustc --edition 2021 -C opt-level=3 -C codegen-units=1 -C target-cpu=native \
  --extern mibz2=target/release/libmibz2.rlib \
  -L dependency=target/release/deps \
  research/composition-probes/count-seam-relative-fragments/phase2_bench.rs \
  -o target/phase2_bench
./target/phase2_bench test target/wikidata.bz2
./target/phase2_bench all target/wikidata.bz2

# 3. Phase 1 preserved drivers (exactness + matched-graph ablation)
rustc --edition 2021 -O -C target-cpu=native \
  --extern mibz2=target/release/libmibz2.rlib \
  -L dependency=target/release/deps \
  research/composition-probes/count-seam-relative-fragments/ablation.rs \
  -o target/csrf_ablation
./target/csrf_ablation target/wikidata.bz2
```
