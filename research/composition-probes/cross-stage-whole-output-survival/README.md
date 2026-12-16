# Cross-Stage Safe Composition & Whole-Output Survival (`decoder-composition--cross-stage-whole-output-survival`)

Isolated composition and survival investigation under `research/composition-probes/cross-stage-whole-output-survival/`. Zero edits to root `src/`, `Cargo.toml`, `Cargo.lock`, or `bench/workstation-queue.txt`.

> **Evidence boundary:** All local timings are 2-vCPU Xeon VM measurements (`os.wait4` exact process CPU, peak RSS `ru_maxrss`, minor page faults `ru_minflt`, plus in-child API elapsed time and full consumed wall time over every output byte). They establish mechanism validity, constituent attribution, route-survival behavior, and zero-RSS discipline; target-machine physical i9-10900K confirmation is required before production adoption.

---

## 1. Question & Constituents

We tested three completely disjoint, 100%-safe-Rust (`#![forbid(unsafe_code)]` core, zero new `unsafe`, zero RSS overhead) worker mechanisms independently and composed against current production `master` (`49ab56d03bc584233663eae57c5d2811f9652cc7`, which includes `#3468`'s 4–7T full-count `OpenCells` default):

1. **Stage S (`s` — `#3475` `D11g_adaptive_1lane_g`):** per-group selector-usage-gated Huffman table build (`pair_sel = 16`, `triple_sel = 128`, `sublut_sel = 8`) + fixed-size `[u8; 4112]` direct-window 1-lane `!multi` `Fixed7x4`/`Fixed8x4` speculative quad & 5-step single BMI2 leaves (`huff_d11g.rs`, `src/huff.rs`, `src/block.rs`).
2. **Stage C (`c` — `#3487` `ord_regw_pre`):** single-pass `ordered_lists_narrow` + register-cached `(word_x, word_y)` `ordered_reduce_regword` + uniform branchless `put_short` + `long_hash_plus` pre-copy `LONG` dedup (`src/open/endpoint/out_scratch_flat.rs`).
3. **Stage E (`e` — `#3492` `B3_movups`):** by-reference `[u8; 16]` `SelfDesc16` slots with byte-15 length + zero-bounds-check `[u8; 4112]` circular spelling window + packed `2×u16`-in-`u32` evacuation + inline `<=64 B` `movups` LONG copy (`ws_b3movups.rs`, `src/open/out_tail_tour.rs`, `src/open.rs`).
4. **Composed Worker Arms (`ce = c + e`, `sce = s + c + e`):** integrates `long_hash_plus` (`wlen >= 15`) directly into `SelfDesc16`'s `seal()` alongside `ordered_reduce_regword` and Stage S.
5. **Delivery Reference (`#3486` `direct` — `prefix-budget-placement`):** unmodified `#3486` (`39bc105bb` + `efc1abc5cc`) overlaid only for the 2×2 whole-output survival and compounding comparison (`decode_parallel` vs `#3486` bounded direct placement).

All four complete public/whole-output contracts were measured end-to-end on **Wikidata ×4 (`838,800,784 B` decoded)** and six guard corpora (`text`, `text_x8`, `runs`, `pattern`, `random`, `records`), charging resident input, allocation, decode, CRC verification, complete byte consumption (4-way unrolled `u64` word fold over every byte), and deallocation.

---

## 2. Gate 0: Exactness, Safety, Malformed Parity & Unit Tests

- **6-arm × 6-corpus × 5-route exact parity (`results/verify_base.txt`):** `stock`, `s`, `c`, `e`, `ce`, `sce` produced 100% identical decoded lengths and byte-exact FNV-1a 64-bit digests across `wikidata.bz2` (`209,700,196 B`), `text.bz2` (`31,750,742 B`), `runs.bz2` (`20,000,375 B`), `pattern.bz2` (`39,200,000 B`), `random.bz2` (`16,000,000 B`), and `records.bz2` (`19,200,000 B`) on `seq`, `pool(2W, 4W)`, `bz(2T, 4T)`, `whole(2T, 4T)`, and `#3486 direct(2T, 4T)`.
- **Malformed-input parity:** 100% identical `ErrorKind` across all 6 arms on all 6 crafted fixtures in `research/composition-probes/fused-adaptive-open-stack/data/malformed/`, 5 synthetic corruptions (`empty`, `bad_hdr`, `bad_level`, `bad_magic`, `trunc_hdr`), and per-corpus mid-stream truncations and bad-CRC flips.
- **Codegen audit (`objdump -dC`):** **0 `vzeroupper` instructions** in modified `SCE` hot functions (`huff_d11g`, `ws_b3movups`, `ordered_reduce_regword`, `try_walk_movups`).
- **Library unit tests:** `cargo test --release --locked --lib -- open:: block:: huff:: pooled::` on the pure-safe staged `sce` tree (zero `#3486` overlay, zero new `unsafe`): **69 passed, 0 failed, 5 ignored** (the 5 stock white-box tests ignored by default under `out-scratch-flat`).

---

## 3. Constituent Attribution & Route-Survival Results (Wikidata ×4, `838,800,784 B`)

### 3.1 Borrowed In-Memory Pool (`pool` 2W, `T=3 W=2`, `N=6` balanced rounds, `BASE`)

| Arm | Median CPU (ms) | CPU / `stock` [95% CI] | Wins | Wall / `stock` [95% CI] | Peak RSS (MiB) | RSS / `stock` |
|---|---:|---|---:|---|---:|---:|
| `stock` | 2480.5 | `1.0000` [ref] | — | `1.0000` [ref] | 91.5 | 1.0000 |
| `s` (`#3475 D11g`) | 2526.9 | `1.0148 [1.0088, 1.0209]` | 0/6 | `0.9646 [0.9126, 1.0196]` | 91.5 | 0.9992 |
| `c` (`#3487 ord_regw_pre`) | 2504.5 | `1.0041 [0.9788, 1.0301]` | 3/6 | `0.9232 [0.8509, 1.0017]` | 91.5 | 0.9998 |
| **`e` (`#3492 B3_movups`)** | **2261.2** | **`0.9182 [0.9049, 0.9318]`** | **6/6** | **`0.8530 [0.7743, 0.9396]`** | **91.5** | **0.9999** |
| `ce` (`c + e`) | 2360.6 | `0.9469 [0.9247, 0.9696]` | 6/6 | `0.9030 [0.7505, 1.0864]` | 91.5 | 1.0001 |
| **`sce` (`s + c + e`)** | **2302.8** | **`0.9249 [0.9026, 0.9477]`** | **6/6** | `0.9336 [0.7877, 1.1064]` | **91.5** | **1.0000** |

### 3.2 Critical `#3468` Dispatch Boundary on Complete Contiguous `decode_parallel` (`T=2` vs `T=4`, `N=6`)

| Contract | Arm | Median CPU (ms) | CPU / `stock` [95% CI] | Wins | API / `stock` [95% CI] | Wall / `stock` | Peak RSS (MiB) |
|---|---|---:|---|---:|---|---:|---:|
| `whole` **T=2** (eager `Cells`) | `stock` | 4238.8 | `1.0000` [ref] | — | `1.0000` [ref] | 1.0000 | 904.2 |
| `whole` **T=2** (eager `Cells`) | `e` | 4356.6 | `1.0004 [0.9318, 1.0740]` | 1/6 | `1.0484 [0.9158, 1.2002]` | 1.0472 | 904.7 |
| `whole` **T=2** (eager `Cells`) | `ce` | 4277.8 | `0.9962 [0.9068, 1.0945]` | 2/6 | `1.0495 [0.8721, 1.2630]` | 1.0416 | 906.2 |
| `whole` **T=2** (eager `Cells`) | `sce` | 4426.2 | `1.0339 [0.9162, 1.1666]` | 1/6 | `1.1414 [0.8840, 1.4737]` | 1.1192 | 905.7 |
| `whole` **T=4** (`#3468 OpenCells`) | `stock` | 3373.4 | `1.0000` [ref] | — | `1.0000` [ref] | 1.0000 | 878.9 |
| `whole` **T=4** (`#3468 OpenCells`) | `s` | 3371.0 | `1.0035 [0.9461, 1.0644]` | 4/6 | `0.9490 [0.8669, 1.0390]` | 0.9437 | 878.0 |
| `whole` **T=4** (`#3468 OpenCells`) | `c` | 3392.4 | `1.0081 [0.9649, 1.0532]` | 4/6 | `0.9514 [0.8651, 1.0463]` | 0.9448 | 877.4 |
| `whole` **T=4** (`#3468 OpenCells`) | `e` | 3145.1 | `0.9549 [0.8571, 1.0639]` | 5/6 | `0.8920 [0.7607, 1.0460]` | 0.8987 | 880.9 |
| `whole` **T=4** (`#3468 OpenCells`) | `ce` | 3232.7 | `0.9510 [0.9159, 0.9875]` | 6/6 | `0.8710 [0.7922, 0.9577]` | 0.8742 | 879.8 |
| **`whole` T=4 (`#3468 OpenCells`)** | **`sce`** | **3122.9** | **`0.9219 [0.8837, 0.9618]`** | **6/6** | **`0.8587 [0.7869, 0.9371]`** | **0.8572** | **880.8** |

**Finding:** At `T=2`, `decode_parallel` runs eager `Cells` (`4238.8 ms` CPU, `8270.7 ms` API) and **completely bypasses** Open-stage worker optimizations (`e/stock = 1.0004x`). At `T=4`, `#3468` enables lazy `OpenCells` (cutting baseline CPU `-20.4%` to `3373.4 ms` and API wall `-53.5%` to `3842.7 ms`), and worker optimizations survive intact into complete contiguous output.

### 3.3 Public `BzReader::parallel` (`T=4`, `#3468 OpenCells`, Wikidata ×4, `N=6`)

| Arm | Median CPU (ms) | CPU / `stock` [95% CI] | Wins | Wall / `stock` [95% CI] | Peak RSS (MiB) | RSS / `stock` |
|---|---:|---|---:|---|---:|---:|
| `stock` | 2414.8 | `1.0000` [ref] | — | `1.0000` [ref] | 91.6 | 1.0000 |
| **`e`** | **2240.0** | **`0.9316 [0.9236, 0.9396]`** | **6/6** | `0.9581 [0.8761, 1.0477]` | **91.8** | **1.0016** |
| `ce` | 2322.2 | `0.9598 [0.9365, 0.9837]` | 6/6 | `0.9948 [0.8719, 1.1349]` | 92.3 | 1.0092 |
| **`sce`** | **2241.6** | **`0.9284 [0.9110, 0.9461]`** | **6/6** | `0.9469 [0.8365, 1.0720]` | **91.8** | **1.0018** |

### 3.4 Exact Paired 2×2 Whole-Output Interaction (`Worker × #3486 Direct Placement`, `T=4`, Wikidata ×4, `N=6`)

Interleaved four-arm rounds (`stock+whole`, `cand+whole`, `stock+direct`, `cand+direct`) isolate the exact interaction ratio `I = (cand+direct / stock+direct) / (cand+whole / stock+whole)`:

| Worker Arm | `cand / stock` on `whole(4)` CPU | `cand / stock` on `#3486 direct(4)` CPU | `cand / stock` on `#3486 direct(4)` API | CPU Interaction `I` [95% CI] | API Interaction `I` [95% CI] |
|---|---|---|---|---|---|
| **`e` (`B3_movups`)** | **`0.9543 [0.9343, 0.9747]`** (6/6) | **`0.9451 [0.9376, 0.9527]`** (6/6) | **`0.9035`** (`-9.65%`) | **`0.9904 [0.9722, 1.0090]`** | **`0.8994 [0.8196, 0.9870]`** |
| **`sce` (`S+C+E`)** | **`0.9558 [0.9319, 0.9803]`** (5/6) | **`0.9611 [0.9352, 0.9878]`** (6/6) | `0.9993` | **`1.0056 [0.9668, 1.0459]`** | `0.9721 [0.8786, 1.0755]` |

**Key survival & compounding result:**
- **Zero interference on CPU:** Both `e` (`I_cpu = 0.9904`) and `sce` (`I_cpu = 1.0056`) compound multiplicatively with `#3486` bounded direct placement.
- **Super-additive API leverage for `e`:** Because stock `decode_parallel` dilutes worker wall speedups behind its serial assembler/copier tail, removing that copy via `#3486` lets `e`'s `-5.49%` worker CPU win convert into `-9.65%` API wall savings (`I_api = 0.8994 [0.8196, 0.9870]`).
- **Retention ladder for `e` vs `stock` (Wikidata ×4 CPU):**
  - `pool(2W)`: `-8.18%` (100% baseline)
  - `bz(4T)` (`#3468`): `-6.84%` (84% retention)
  - `whole(4T)` (`#3468`): `-4.57%` (56% retention — diluted by 838.8 MB whole-output page-faulting and assembler copy)
  - `#3486 direct(4T)`: `-5.49%` CPU / `-9.65%` API (67% CPU retention, restored API leverage)

---

## 4. Off-Wikidata Guard Corpora (`N=4`, `BASE`, `pool 2W` / `whole 4T` / `direct 4T`)

| Corpus | Route | `e` CPU / `stock` [95% CI] | `ce` CPU / `stock` [95% CI] | `sce` CPU / `stock` [95% CI] | Notes |
|---|---|---|---|---|---|
| `text.bz2` | `pool` | **`0.9667 [0.9412, 0.9928]`** (4/4) | `0.9858 [0.9207, 1.0556]` | `0.9688 [0.8933, 1.0506]` | `e` & `sce` win; RSS `0.96–0.98x` |
| `text.bz2` | `direct` | `1.0190 [0.9915, 1.0473]` | **`1.0269 [1.0079, 1.0463]`** (0/4) | `1.0047 [0.9728, 1.0375]` | `ce` regresses on `BASE` |
| `text_x8.bz2` | `pool` | `1.0185 [0.9814, 1.0571]` | **`1.0277 [1.0083, 1.0474]`** (0/4) | `1.0048 [0.9869, 1.0230]` | `ce` regresses; `sce` API `0.9683` |
| `text_x8.bz2` | `whole` | `0.9435 [0.7504, 1.1862]` | `1.0275 [0.9760, 1.0816]` | `0.9293 [0.7472, 1.1558]` | `e` & `sce` win (`#3468` OpenCells) |
| `text_x8.bz2` | `direct` | `0.9596 [0.8594, 1.0714]` (3/4) | `1.0090 [0.9437, 1.0789]` | `0.9650 [0.8812, 1.0568]` (3/4) | `e` & `sce` survive on direct |
| `random.bz2` | `pool` | `1.0189 [0.9732, 1.0669]` | `1.0012 [0.9563, 1.0483]` | **`0.9603 [0.9323, 0.9892]`** (4/4) | **Stage S (`D11g`) wins `-4.0%` CPU, API `0.8254` (4/4)** |
| `random.bz2` | `direct` | `0.9871 [0.9736, 1.0008]` (4/4) | `0.9856 [0.9691, 1.0025]` (4/4) | **`0.9589 [0.9333, 0.9852]`** (4/4) | **Stage S survives intact on `#3486` direct** |
| `records.bz2` | `pool` | `1.0168 [0.9648, 1.0716]` | `1.0059 [0.9799, 1.0326]` | `1.0102` (API **`0.9138 [0.8684, 0.9617]`** 4/4) | Neutral CPU, faster API |
| `pattern.bz2` | `pool` | `0.9791 [0.8207, 1.1682]` | `0.9685 [0.9233, 1.0159]` | `0.9530 [0.8631, 1.0523]` | All faster; RSS `0.96–0.98x` |
| `runs.bz2` | `pool` | `1.0064 [0.9432, 1.0738]` | `1.0116 [0.9345, 1.0951]` | `0.9971 [0.8948, 1.1111]` | Neutral |

---

## 5. Preserved Negative & Scoped Findings

1. **`ce` (`#3487 ord_regw_pre` + `#3492 B3_movups`) loses `+2.8%` vs pure `e` on `BASE`:** On `pool(2W)` (`0.9469x` vs `0.9182x`), `bz(4T)` (`0.9598x` vs `0.9316x`), and `text`/`text_x8` guards (`1.0269–1.0277x`, 0/4), adding `ord_regw_pre` + `long_hash_plus` onto `B3_movups` consistently trailed pure `B3_movups` on `BASE`. Under frozen rule **R1**, Stage C does not earn automatic inclusion on top of `B3_movups` without physical i9 confirmation.
2. **Standalone `s` (`#3475 D11g`) regresses `+1.48%` CPU (`1.0148 [1.0088, 1.0209]`, 0/6) on `BASE` Wikidata ×4 `pool(2W)`**, while delivering decisive **`-4.0%`..`-4.1%` end-to-end CPU wins (`4/4` on both `pool` and `#3486 direct`)** on `random.bz2`. Testing **`e` vs `s+e` (without `c`) vs `sce`** on physical i9 cleanly resolves whether the `!multi` guard gain is worth the Wikidata code-layout trade-off.
3. **`decode_parallel(2)` bypasses Open-stage optimizations completely (`1.0004x`)** because `T=2` routes to eager `Cells`; any Open-kernel production evaluation of `decode_parallel` must evaluate `T >= 4` (where `#3468` routes to `OpenCells`) or pair with `#3402` (low-thread Open).
4. **Local VM constraint:** Due to the 2-vCPU VM custody deadline (`18:14 UTC`), the dual `JCC-32B` confirmation build was not completed locally; physical i9-10900K measurement via `child.sh` (which compares `stock`, `e`, `ce`, `sce` across `mibz2-lend`, `mibz2`, and `mibz2-whole` on real 10-core i9 hardware) is the next authoritative gate.

---

## 6. Reproduction & Prepared Physical i9 Path

```sh
# 1. Stage, build, and verify all 6 arms (zero root src/ edits)
python3 research/composition-probes/cross-stage-whole-output-survival/stage.py stock s c e ce sce --with-direct
python3 research/composition-probes/cross-stage-whole-output-survival/stage.py sce --test
python3 research/composition-probes/cross-stage-whole-output-survival/bench.py verify --with-direct

# 2. Reproduce Wikidata x4 survival & 2x2 interaction
python3 research/composition-probes/cross-stage-whole-output-survival/bench.py cell --with-direct --route pool --threads 3 --workers 2 --rounds 6
python3 research/composition-probes/cross-stage-whole-output-survival/bench.py cell --with-direct --route whole --threads 4 --workers 4 --rounds 6
python3 research/composition-probes/cross-stage-whole-output-survival/bench.py cell --with-direct --route bz --threads 4 --workers 4 --rounds 6 --arms stock e ce sce
python3 research/composition-probes/cross-stage-whole-output-survival/bench.py inter2x2 --with-direct --threads 4 --rounds 6 --arms e sce
python3 research/composition-probes/cross-stage-whole-output-survival/bench.py stage3 --with-direct --rounds 4 --arms stock e ce sce
```

`child.sh` and `transfer.py` package the minimal decisive 2×2 physical i9-10900K comparison (`bench/cooperative/bench-cross-stage-spell-direct-i9.json`, protocol in `TRANSFER.md`) over complete contiguous `decode_parallel` output at 10 unrestricted threads on Wikidata ×4 (`838,800,784 B`) plus Wikidata ×1, `text-x8`, `text`, and `random` guards:
- `stock` (`stock-ab` `mibz2-whole`): unmodified 0.5.30 `decode_parallel`
- `direct` (`stock-ab` `direct`): `#3528` corrected production direct placement semantics (measured widths `10/10/8/8/3`, never `9`)
- `spell` (`spell-ab` `mibz2-whole`): `#3492 B3_movups` safe `SelfDesc16` spelling (`#![forbid(unsafe_code)]`) alone
- `spell-direct` (`spell-ab` `direct`): `#3492 B3_movups` safe spelling composed with `#3528` direct placement

```sh
# 3. Validate compiled-child handshake, cached builds, and frozen scorer tests
just validate-bench-cross-stage-spell-direct-i9
python3 -B research/composition-probes/cross-stage-whole-output-survival/score.py --carry "$(git rev-parse HEAD)"
```
