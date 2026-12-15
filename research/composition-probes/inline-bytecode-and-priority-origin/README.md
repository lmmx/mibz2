# Inline-Literal Excursion-ID Bytecode & Header-Priority Partial-Piece Origin

- **Investigation:** `decoder-composition--inline-bytecode-and-priority-origin`
- **Mechanisms:** `inline-literal-excursion-id-bytecode` (Part A), `header-priority-partial-piece-origin` (Part B)
- **Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) (Sections 1–3 frozen at `fe846212b`; Stage 4 post-`#3173`/`#3183` recovery amendments frozen at `08960bdf3` prior to Stage 4 runs)
- **Raw logs:** [`results_stage1.txt`](results_stage1.txt), [`results_stage2.txt`](results_stage2.txt), [`results_stage3.txt`](results_stage3.txt) (preserved interrupted run), [`results_stage4.txt`](results_stage4.txt), [`results_stage4_partb75.txt`](results_stage4_partb75.txt)
- **Safety & scope:** `#![forbid(unsafe_code)]` across the entire standalone crate; zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`. Local 2-vCPU Xeon VM measurements only (no physical i9 speed claim and no production adoption claim).

---

## Executive Verdicts (Against Frozen Rules)

| Rule | Scope | Outcome | Authoritative Evidence |
|---|---|---|---|
| **Rule 0** | Exactness, CRC, malformed-input & safety gate | **PASS** | `#![forbid(unsafe_code)]`; 4/4 unit test suites (2,046 exhaustive binary words `n=1..=10` covering `count=0/1`, overlaps, wrap-around, periodic blocks, `RunUnfinished`; irregular random block; `BadOrigPtr`; `FoldCarry`); 100% byte-for-byte, block CRC, 12-stream combined CRC, and ordered `u64` fold parity across all 431 Wikidata blocks (`209,700,196` B ×1, fold `9775254206421024466`; `838,800,784` B ×4, fold `2207528678264994632`) across all 12 tested arms. |
| **Rule 1** | Programme footprint & `#3101` 20 MiB L3 rotation residency | **PASS (`IB_std`, `IB_pair32_256`, `IB_pair32`)** | `IB_std` cuts ×4 programme **−39.10%** (`301.33 → 183.51 MB`) and eliminates 9W grouped `P` breaches **`915/916 → 0/916`** (max `20.79 MiB`). `IB_pair32_256` cuts **−36.06%** (`192.68 MB`, `0` spilled excursions) to **`4/916`** (`0.44% < 5%`, max `20.99 MiB`). `IB_pair32` cuts **−33.14%** (`201.47 MB`) to **`24/916`** (`2.62% < 5%`). `IB_fused32` (−10.18%, `827/916`) and `IB_run` (−24.27%, `228/916`) fail. |
| **Rule 2 / 2R** | Supplied evaluator speed (`<= 1.05x IS_ref`, exact CPU + wall, 7 paired rounds) | **FAIL (STOP)** | Every compact representation pays a **1.30–1.45× 1T CPU** (`0/7`) and **1.11–1.28× 2W CPU** (`1–2/7`) dispatch penalty vs `IS_ref`'s 4-instruction branchless single-pool 32B burst (`193.37 ms` 1T CPU; `315.69 ms` 2W CPU). Best compact arm `IB_pair32_256` runs at `1.3030x [1.1962, 1.3633]` (1T CPU) and `1.1860x [0.9554, 1.2945]` (2W CPU). |
| **Rule 3 / 3R** | Paid acquisition-to-delivery ledger (`<= 0.95x Shipped`) | **FAIL vs Shipped (STOP); 11–12× speedup vs `#3053` dense prep** | Zero-`HashMap` run-space interval exchange cuts paid island+sparse-count acquisition **11.3–12.2×** vs `#3053` dense prep (`1,346.66 ms` `IB_run_local_h8` and `1,243.85 ms` `IB_run_direct_h16` vs `15,199.21 ms` `IS_ref_paid` CPU). However, all paid run-exchange arms lose **2.06–2.31×** to `Shipped` (`599.51 ms` CPU). Eliminating intermediate bytecode (`IB_run_direct` vs `IB_run_local`) saves ~45–60 ms CPU (~2× shipped AVX2 `unrle` = `24.92 ms`), confirming `#3183`: intermediate island bytecode is pure overhead when paid for. |
| **Rule 4 / 4R** | Paid header-priority partial-piece ledger & post-`#3178` coarse-cut control | **FAIL (STOP); confirms `#3178` reversal** | `Prio_Header_50` costs **25.20×** `Serial_Full` (`17,182.70` vs `681.88 ms` CPU) and `Prio_Header_75` costs **17.90×** (`11,881.82` vs `663.78 ms` CPU). Entrance discovery alone costs **4.55× / 3.62×** `Serial_Full`'s entire front end (`788.52 / 682.06` vs `173.22 / 188.59 ms` CPU). Post-`#3178` coarse cuts (`193` pieces/large block, `45,167` total pieces vs `25.25M`) slash `relocate+gf2+fold` **151×** (`10,176.61 → 67.34 ms` CPU) with zero-copy `Coarse_193_Slice` beating `Coarse_193_Gather` (`67.34` vs `98.91 ms` CPU), yet paid `LF`/`Psi`/vertex-RLE1 + uncontracted walk still keeps total cost at **13.89–14.49× `Serial_Full`**. |

**Bottom-line disposition:** **Scoped STOP — no physical i9 workstation run justified.** Both mechanisms sharpen the constructive origin boundary established after PR `#3173` and PR `#3183`: compacting the supplied island programme removes `#3101`'s 20 MiB L3 rotation breach (`915/916 → 0/916`), and coarse cuts remove the reader relocation tax (`151×` drop), but neither lowers paid acquisition-to-delivery cost below shipped `OpenCells + AVX2 unrle + CRC`.

---

## Part A: Inline-Literal Excursion-ID Bytecode (`inline-literal-excursion-id-bytecode`)

### A1. Constructive Anatomy, Footprint & `#3101` 20 MiB L3 Rotation Residency

Across the pinned Wikidata ×1 corpus (`431` blocks, `209,706,557` pre-RLE1 bytes, `209,700,196` expanded bytes), `island-loans-i9`'s `(h=8, min=8)` decomposition consists of:
- **Single-use literal islands:** `25,333,247` B (`12.08%` of pre-RLE1 text, yet `64.78%` of `IS_ref`'s `39.10 MB/copy` pool).
- **Distinct reused wide excursions:** `13,756,884` B (`35.18%` of pool; max single-block `dict_pool = 86,304 B`), expanding to `184,373,310` B (`87.92%` of text, `13.40×` average reuse).

Separating the L2-hot reused dictionary (`dict_pool`, `54.93 MB` across ×4) from sequential single-use literals and avoiding 32-byte command explosion cuts programme bytes and 9-worker grouped `P` rotation residency (`2W = 18` live groups per `#3101`):

| Programme | ×4 Total (MB) | vs `IS_ref` | Ops / Stream | `P` (9W grp) Median B | `P` Max B | `P` `> 20 MiB` | `C/F/S` `> 20 MiB` | Rule 1 |
|---|---:|---:|---|---:|---:|---:|---:|---|
| `IS_ref` (`#3053`) | 301.33 | 0.00% | 36.09M ops (144.37 MB) | 21,916,128 | 23,165,492 | **915/916** | 0 | Baseline |
| `IB_std` | **183.51** | **−39.10%** | 124.48 MB bytecode | 19,667,434 | 20,786,064 | **0/916** | 0 | **PASS** |
| `IB_pair32_256` | **192.68** | **−36.06%** | 8.94M ops (35.76 MB) | 19,833,022 | 20,986,466 | **4/916 (0.44%)** | 0 | **PASS** |
| `IB_pair32` | **201.47** | **−33.14%** | 11.14M ops (44.55 MB) | 20,013,415 | 21,114,198 | **24/916 (2.62%)** | 0 | **PASS** |
| `IB_run` (zero-HashMap) | 228.21 | −24.27% | 134.32 MB bytecode | 20,498,390 | 21,645,729 | 228/916 | 0 | FAIL |
| `IB_fused32` | 270.66 | −10.18% | 28.45M ops (113.80 MB) | 21,382,361 | 22,330,374 | 827/916 | 0 | FAIL |

`IB_run` is `44.70 MB` larger than `IB_std` across ×4 because run-space interval exchange emits one dictionary entry per band (`257,756` entries vs `122,758` HashMap-deduplicated entries in `IB_std`).

### A2. Supplied Evaluator Speed (7 Paired Shuffled Rounds, ×4 = 838.8 MB/call)

Per `#3151`, exact nanosecond CPU time was measured via `/proc/self/schedstat` (1T) and per-thread `/proc/thread-self/schedstat` summed after `thread::scope` joins (2W) alongside wall time on the shared 2-vCPU Xeon VM:

| Arm | 1T Wall (ms) | 1T CPU (ms) | 1T Paired CPU Ratio `[min, max]` | 2W Wall (ms) | 2W CPU (ms) | 2W Paired CPU Ratio `[min, max]` | Rule 2/2R |
|---|---:|---:|---|---:|---:|---|---|
| `IS_ref` | 386.99 | **193.37** | 1.0000x (baseline) | 549.73 | **315.69** | 1.0000x (baseline) | Baseline |
| `IB_std` | 559.42 | 278.90 | 1.4386x `[1.3862, 1.6155]` (0/7) | 669.07 | 390.53 | 1.2753x `[1.1732, 1.4694]` (0/7) | FAIL |
| `IB_pair32` | 511.42 | 254.14 | 1.3124x `[1.1863, 1.4151]` (0/7) | 540.31 | 322.59 | 1.1813x `[0.9838, 1.2501]` (2/7) | FAIL |
| `IB_pair32_fast` | 537.22 | 266.38 | 1.3785x `[1.2692, 1.4088]` (0/7) | 653.69 | 382.79 | 1.2366x `[0.9435, 1.4407]` (1/7) | FAIL |
| `IB_pair32_256` | 510.25 | 254.04 | 1.3030x `[1.1962, 1.3633]` (0/7) | 584.27 | 348.47 | 1.1860x `[0.9554, 1.2945]` (1/7) | FAIL |
| `IB_fused32` | 509.46 | 252.75 | 1.3225x `[1.1995, 1.6635]` (0/7) | 539.63 | 313.26 | 1.1116x `[0.9330, 1.2784]` (2/7) | FAIL |
| `IB_run` | 562.61 | 279.79 | 1.4476x `[1.3318, 1.5381]` (0/7) | 682.71 | 396.17 | 1.2646x `[0.9815, 1.4105]` (1/7) | FAIL |

**Mechanism behind the 1.30–1.45× 1T dispatch wall:** `IS_ref`'s inner loop executes **one** unconditional 32-byte guarded copy from **one** base pointer (`pool`) with zero branches (`36.09M` copies total). Splitting `lit_stream` and `dict_pool` or packing variable-length spans forces either (i) data-dependent branch mispredicts (`IB_std`, `IB_pair32`, `IB_pair32_fast`, `IB_pair32_256`: `1.30–1.44×` CPU) or (ii) two unconditional 32-byte copies per op (`IB_fused32`: `56.90M` copies = `1.58×` copy volume, `1.32×` CPU, while forfeiting the residency win).

### A3. Complete Paid Acquisition-to-Delivery Cost Ledger & Dissection (×1, 431 Blocks, 5 Rounds)

All arms start from the same pre-scanned `Symbols` and charge MTF/runs, BWT/interval exchange, programme build (if any), RLE1 expansion, CRC-32/BZIP2, and ordered `u64` fold:

| Arm | Wall (ms) | CPU (ms) | vs `Shipped` CPU | vs `IS_ref_paid` | CPU Stage Breakdown (ms) |
|---|---:|---:|---:|---:|---|
| **`Shipped`** (`Open/Cells+unrle+crc`) | 839.18 | **599.51** | 1.000x | 0.039x | `runs=65.29`, `bwt=450.45`, `unrle=24.92`, `crc+fold=29.44` |
| `IB_run_direct_h16` (no bytecode) | 1,762.38 | **1,243.85** | 2.059x `[2.018, 2.971]` | **0.082x** | `runs=75.51`, `rx=1,057.52`, `crc+fold=42.94` |
| `IB_run_local_h16` (ephemeral IB) | 1,371.27 | 1,264.51 | 2.176x `[2.069, 2.188]` | 0.083x | `runs=105.76`, `rx=1,068.75`, `eval+crc=82.96` |
| `IB_run_direct_h8` (no bytecode) | 1,304.87 | 1,287.19 | 2.196x `[2.103, 2.317]` | 0.085x | `runs=88.04`, `rx=1,160.46`, `crc+fold=30.67` |
| `IB_run_local_h8` (ephemeral IB) | 1,617.14 | 1,346.66 | 2.305x `[2.239, 2.322]` | 0.089x | `runs=84.02`, `rx=1,166.86`, `eval+crc=75.72` |
| `IB_run_global_h8` (materialised ×1) | 1,454.18 | 1,375.99 | 2.295x | 0.091x | full `Vec<InlineProgram>` retained before eval |
| `IS_ref_paid` (`#3053` dense prep) | 28,898.99 | 15,199.21 | 25.353x | 1.000x | `mtf+lf+lap=13,363.28`, `tape+stops=1,091.63`, `eval+crc=62.69` |

**Exact CPU dissection of `RunExchangeScratch` (`rx` stage, ms):**

| Arm | `pass1` | `tiles_dir` | `trace` | `wire` | `cycle_emit` | Total `rx` |
|---|---:|---:|---:|---:|---:|---:|
| `IB_run_local_h8` | 119.16 | 24.69 | 416.36 | 198.37 | 404.27 | 1,166.86 |
| `IB_run_direct_h8` | 79.77 | 20.03 | 431.47 | 223.66 | 393.50 | 1,160.46 |
| `IB_run_local_h16` | 91.20 | 15.36 | 215.13 | 232.57 | 498.50 | 1,068.75 |
| `IB_run_direct_h16` | 79.70 | 0.00 | 244.45 | 234.32 | 479.03 | 1,057.52 |

Three quantitative conclusions follow directly:
1. **Zero-`HashMap` run-space exchange is 11.3–12.2× faster than `#3053`'s dense `Lap + HashMap + classify`** (`1.24–1.35 s` vs `15.20 s` CPU), proving that dense `LF`, `HashMap` interning, and the 209.7 MB pre-RLE1 `Cursor::classify` scan genuinely disappear.
2. **Intermediate bytecode materialisation is strictly dominated by direct emission (`#3183` confirmation):** `IB_run_direct_h8` saves `59.5 ms` CPU vs `IB_run_local_h8` (`eval+crc 75.72 → crc+fold 30.67` + `~11 ms` in `cycle_emit`), while `Shipped`'s entire AVX2 `unrle` costs only `24.92 ms` (`4.2%` of decode CPU). Paying `~45–60 ms` to materialise and re-evaluate an island programme cannot beat writing directly to output.
3. **Single-lane retained-cycle pointer chasing dominates `rx`:** Even at `h = 16` where `trace` drops in half (`431 → 244 ms`), single-lane `cycle_emit` alone (`479 ms` CPU) exceeds `Shipped`'s entire `OpenCells` (`450.45 ms`, which uses balanced `endpoint.rs` + multi-lane MLP `lanes::walk`).

---

## Part B: Paid Header-Priority Partial Pieces vs Post-`#3178` Coarse-Cut Control

Measured directly from raw compressed `corpora/wikidata.bz2` bits (`11,854,933` B, `431` blocks, `12` streams):

| Arm | Pieces (×1) | Wall (ms) | CPU (ms) | vs `Serial_Full` CPU | Front / Entrance CPU (ms) | `lf+psi+rle1` (ms) | Piece Build (ms) | `relocate+gf2+fold` (ms) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`Serial_Full`** (Stage 4 main) | 431 | 1,389.71 | **681.88** | 1.000x | `173.22` (`read 103.24 + mtf_runs 69.98`) | — (`bwt_open 439.28`) | — (`unrle 19.59`) | — (`crc+fold 11.86`) |
| **`Serial_Full`** (`--part-b75` pair) | 431 | 1,179.03 | **663.78** | 1.000x | `188.59` (`read 85.25 + mtf_runs 103.34`) | — (`bwt_open 413.87`) | — (`unrle 35.85`) | — (`crc+fold 25.48`) |
| **`Coarse_193_Gather`** (`#3178` J) | **45,167** | 21,728.38 | 9,469.23 | 13.887x | `348.03` (`read 111.30 + mtf 236.73`) | 1,198.59 | 7,823.70 | **98.91** |
| **`Coarse_193_Slice`** (`#3178` W) | **45,167** | 24,905.55 | 9,877.28 | 14.485x | `372.00` (`read 93.09 + mtf 278.91`) | 1,236.13 | 10,062.61 | **67.34** |
| **`Prio_Header_75`** (`16:40/16:52`) | 7,746,604 | 15,107.39 | 11,881.82 | 17.900x | `682.06` (`3.617x` front) | 1,619.68 | 6,206.54 | 2,977.23 |
| **`Prio_Header_50`** (`16:40/16:52`) | **25,254,475** | 53,132.31 | 17,182.70 | **25.199x** | `788.52` (`4.552x` front) | 1,457.57 | 4,325.84 | **10,176.61** |

**Exact Part B Obligation Accounting (Reproducing Persistent III `16:40` & `16:52` on Real `.bz2` Bits):**
- **Selectors & bits (`Prio_Header_50`):** `499,822 / 501,448` used selectors (`1,626` unused), `250,613` early selectors, `40,839,003 / 93,636,008` payload bits (`43.61%`, exact match to `16:40`), `27,424` disjoint early regions (exact match to `16:40`/`16:52`), `86,290,456` late MTF shift bytes, `2,133,591` early pieces `>= 32` B (`121,326,235` raw B = `57.86%`), `10,364` B attached at primary, **`25,254,475` total pieces** (mean `8.3` B/piece), `12,029 / 12,029` exact vertex-attached RLE1 counts.
- **Selectors & bits (`Prio_Header_75`):** `375,936` early selectors, `66,966,986 / 93,636,008` payload bits (`71.52%`), `14,693` disjoint early regions, `46,711,276` late MTF shift bytes, `1,205,335` early pieces `>= 32` B (`191,303,382` raw B = `91.22%`), `38,042` B attached at primary, **`7,746,604` total pieces**, `12,029 / 12,029` exact vertex-attached RLE1 counts.
- **Periodic-block precondition discovered via Rule 0 exhaustive testing:** Per-vertex RLE1 weighting (`D = Psi^4(I(aaaa))`) is 100% exact on all primitive (single-cycle) blocks (including all 431 Wikidata blocks and all `> 1,900` primitive binary words `n = 1..=10`, both valid outputs and `ErrorKind::RunUnfinished` via virtual terminal candidate `orig_ptr ∈ D`), but is structurally impossible on periodic/multi-cycle blocks (e.g., `0^5`, `a^10`), where the same vertex `v` is visited multiple times with differing literal vs count roles and must fall back cleanly to sequential RLE1.

---

## Which Computational Obligations Disappear vs Survive

| Computational Obligation | Disappears? | Quantitative Evidence |
|---|---|---|
| Dense `LF` + `HashMap` interning + 209.7 MB `Cursor::classify` | **Yes (11–12× cheaper)** | `IB_run` acquires exact islands + sparse RLE1 counts in `1.24–1.35 s` CPU vs `15.20 s` `IS_ref_paid`. |
| `#3101` 20 MiB L3 rotation breach on 9W grouped `P` | **Yes (`915/916 → 0/916`)** | `IB_std` (`183.51 MB`, `0/916 > 20 MiB`) and `IB_pair32_256` (`192.68 MB`, `4/916 > 20 MiB`) pull `P` under 20 MiB. |
| Reader relocation & GF(2) CRC tax on coarse cuts (`#3178`) | **Yes (`151×` cheaper)** | `Coarse_193_Slice` (`45,167` pieces) cuts `relocate+gf2+fold` from `10,176.61 ms` (`Prio_Header_50`) to `67.34 ms` CPU, beating `Coarse_193_Gather` (`98.91 ms`). |
| Branchless 32B dispatch speed under split/compact bytecode | **No (1.30–1.45× tax)** | Splitting `lit_stream`/`dict_pool` or adding variable lengths loses the 4-instruction branchless single-pool loop (`193 → 254–279 ms` 1T CPU). |
| Intermediate programme materialisation vs direct emission | **No (pure waste)** | Materialising + evaluating bytecode adds `~45–60 ms` CPU, `~2×` the entire shipped AVX2 `unrle` (`24.92 ms`). |
| Serial Huffman bit-boundary & MTF shift cost for scattered priority regions | **No (3.6–4.6× tax)** | Finding `27,424` / `14,693` disjoint early regions costs `788.52` / `682.06 ms` CPU vs `173.22` / `188.59 ms` for `Serial_Full`'s entire `read_item + mtf_runs`. |
| Fine-piece explosion under header-priority disclosure | **No (`559×` too fine)** | `Prio_Header_50` (`25.25M` pieces) and `Prio_Header_75` (`7.75M` pieces) are `559×` / `171×` finer than `#3178`'s admissible `45K` coarse regime. |
| Paid `LF`/`Psi`/cycle-walk cost even with coarse cuts | **No (13.9–14.5× tax)** | `Coarse_193_Slice` still spends `1.24 s` on `lf+psi+rle1` and `10.06 s` on single-lane `Psi` walk vs `0.68 s` total `Serial_Full`. |

---

## Reproduction

From repository root with pinned `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`):

```sh
cargo test --release --manifest-path research/composition-probes/inline-bytecode-and-priority-origin/Cargo.toml
cargo build --release --manifest-path research/composition-probes/inline-bytecode-and-priority-origin/Cargo.toml
./research/composition-probes/inline-bytecode-and-priority-origin/target/release/inline-bytecode-and-priority-origin corpora/wikidata.bz2
./research/composition-probes/inline-bytecode-and-priority-origin/target/release/inline-bytecode-and-priority-origin corpora/wikidata.bz2 --part-b75
```
