# Width-Stratified & Self-Describing Safe OSF Spelling (`width-stratified-swar-osf-spell`)

**Investigation:** `decoder-composition--width-stratified-swar-osf-spell`  
**Base pin:** `origin/master` @ `b3770017298f3418def43242cd04c4d6223c5206`  
**Safety invariant:** `#![forbid(unsafe_code)]` across every prototype module and driver; zero edits to `src/` or `Cargo.*`.  
**Environment:** 2-vCPU x86-64 Xeon VM (`rustc 1.99.1`, `LTO=fat`, `opt-level=3`, `codegen-units=1`, dual-build `default` and `JCC-32B` (`-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp`)). All timings below are **VM diagnostics**, not i9-10900K claims.

## Executive Summary

We investigated reducing the paid cost of Open OSF final spelling and evacuation (`~19–21%` of single-worker time on the 233 Open Wikidata blocks) purely in safe Rust, starting from width-stratified dictionaries, collective SWAR/pair/quad spelling, page-OR negative certificates, and dynamic free-page evacuation watermarks, and refining based on hardware disassembly and JCC-32B controls.

1. **Winning executable capability (`B3_movups`, [`ws_b3movups.rs`](ws_b3movups.rs)):**
   - **Self-describing 16-byte short dictionary (`SelfDesc16`):** packs each short word (`len 1..=15`) into `&[u8; 16]` with byte 15 storing `len`, eliminating the separate `lens: Vec<u8>` array and its hot-loop lookup. Accessing `slot16.get(w)` **by reference (`&[u8; 16]`)** keeps LLVM emitting a **single 16-byte XMM `movups` load + single 16-byte `movups` store** (avoiding the scalarized 2×8-byte GPR store penalty observed on `Vec<u128>`).
   - **Zero-bounds-check `[u8; 4112]` page window (`off & 4095`):** because every short word has `len <= 15` and every page has `<= 256` codes (`256 * 15 = 3840 < 4096`), `off` never wraps past 4095 inside a page; indexing a fixed-size `&mut [u8; 4112]` window by `off & 4095` eliminates every per-code bounds check and panic branch in safe Rust (`#![forbid(unsafe_code)]`).
   - **Zero-`cur_buf` direct tape reading + packed `2×u16`-in-`u32` evacuation + inline `<= 64 B` `movups` LONG copy:** reads `u16` tape codes directly from `out`'s upper split slice (eliminating the 512 B/page stack copy), halves evacuation memory traffic into `links` (`evac_copy_ms`: `-49.9%`), and avoids `memcpy` call overhead on `16..=64 B` `LONG` words (`81.3%` of decoded bytes come from `LONG`).
   - **Measured `JCC-32B` paid impact on 233 Open Wikidata blocks (`209.70 MB`):**
     - **OSF spelling + evacuation (`spell_total_ms`):** `94.24 → 78.05 ms` (**`-16.18 ms`, `0.8283×` / `-17.2%`**; `spell_pre`: **`-22.2%`**, `evac_copy`: **`-49.9%`**).
     - **Net paid (`seal + spell + evac`):** `109.26 → 96.06 ms` (**`-13.21 ms`, `0.8791×` / `-12.1%`**), closing within `0.11 ms` of whole-decoder wall delta (`502.18 → 488.86 ms`, `-13.32 ms`).
     - **Whole-decoder dual-build confirmation (`B3_movups` vs Stock `S`):**
       - `seq` (`OpenCells`, pinned CPU 0): **`0.9618 [0.9411, 0.9829]` (`10/11`, `JCC-32B`)**, **`0.9456 [0.9255, 0.9661]` (`7/7`, `default`)**.
       - `pool_t2` (`decode_pooled_with_reuse`, `OpenCells`): **`0.9491 [0.9272, 0.9715]` (`7/7`, `JCC-32B`)**, **`0.9568 [0.9405, 0.9734]` (`7/7`, `default`)**.
       - `bz_t8` (`BzReader::parallel_in_memory_as(8, None)`, `OpenCells`): **`0.9740 [0.9566, 0.9917]` (`6/7`, `JCC-32B`)**, **`0.9618 [0.9182, 1.0074]` (`6/7`, `default`)**.
       - **Peak RSS (`VmHWM`):** `0.983–1.001×` (zero memory growth; `SelfDesc16` replaces `inline16` + `lens`).
       - **Correctness:** 100% Gate-0 exact parity (`seq`/`pool_t2`/`bz_t2`/`owned_t2` on Wikidata + 9 synthetic edge/stress/multistream corpora + 44/44 malformed-input error parity) and **`55/55` `cargo test --lib open::` pass** on an isolated copy.

2. **Key negative results and microarchitectural laws established:**
   - **JCC-32B alignment trap on Stock `S`:** Stock `spell_out_u16_v2` suffers a `+10.3%` branch-alignment penalty under `default` builds (`592–632 ms` default vs `503–566 ms` JCC-32B), which made scalarized `Vec<u128>` (`B3_fl`) look like a `7/7` `-6.85%` win in `default` that collapsed to `0.9962 [0.9740, 1.0189]` under `JCC-32B`. Inspecting `objdump` exposed the root cause (LLVM lowering `u128` writes into two 8-byte GPR `mov` stores instead of one 16-byte XMM `movups`), directly motivating `B3_movups`.
   - **Branch-entropy monotonicity law on the `u16` tour tape:** Collective multi-code branches (`8-lit` 44.9%, `4-lit` 59.9%, `c < 256` 55%, 2-code `slot8` pair branch 84.4%) regress whole-decoder CPU monotonically (`+1.9%` to `+4.2%`) because ~15-cycle branch mispredictions exceed saved lookups.
   - **Sparsity of 256-code page-OR certificates & dynamic watermark:** Pure-literal pages are only `0.87%` and pure-`slot8` pages `1.34%` on Wikidata (`LONG` occurs every `~15.5` steps). Dynamic free-page evacuation watermark reduces evacuated codes by only `0.70%` (`30.64% → 29.94%`) on a stage taking `0.65%` of wall time.
   - **4 KiB `u64` `slot8` dedup in Seal:** Cuts `slot8` max footprint `18.6 → 7.5 KiB` but costs `+16.1 ms` in Seal with zero net Spell payoff (`A5` beat `A4` by `-16.1 ms`).

---

## Corpus Pins

- **Primary Wikidata corpus:** `wikidata.bz2` (`11,854,933 B`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), decoded `wikidata.raw` (`209,700,196 B`, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`), 233 Open OSF blocks (`26,567,581` tour visits).
- **Synthetic valid & guard fixtures (9 valid + 22 malformed × 2 routes = 44 malformed checks):** `text_like`, `semi_rand`, `stress_900k`, `periodic_mix`, `empty`, `single_byte`, `long_run`, `multistream`, `off_cycle_thick`.

---

## Stage 0: Structural Census (`stage0_census.py`)

Measured across all 233 Open OSF Wikidata blocks (`26,567,581` visits, `209,697,662 B`):

| Width class | Visits | Visit % | Decoded Bytes % |
|---|---:|---:|---:|
| `len == 1` (literals) | 21,672,913 | 81.58% | 10.34% |
| `len 2..=7` (`slot8` non-lit) | 2,413,536 | 9.08% | 4.16% |
| `len 8..=15` | 733,232 | 2.76% | 3.91% |
| `len == 16` | 39,767 | 0.15% | 0.30% |
| `len >= 17` (`LONG`) | 1,708,133 | 6.43% | **81.29%** |

- **Collective tour-tape hit rates:** pairs both-lit `72.32%`, pairs both-`<=7` `84.36%`, quads all-lit `59.93%`, quads all-`<=7` `74.67%`, quads `<=7 & sum<=16` `74.00%`, octets all-lit `44.92%`.
- **256-code page-OR pure pages:** pure-literal `0.87%`, pure-`slot8` `1.34%`, pure-short `2.27%` (scoped negative).
- **Evacuation fraction:** static `safe_top` `30.64%` (`8,139,476` codes) vs dynamic free-page watermark `29.94%` (`-0.70%`, scoped negative).
- **Dictionary size per block:** stock `inline16` avg `1,656.5` codes (`25.9 KiB`), max `3,541` (`55.3 KiB`).

---

## Stage 1: Iterative Ablation & Disassembly-Driven Refinement

All screens run paired interleaved 5 rounds × 4 passes on pinned CPU 0 (`schedstat` `exec_ms` isolates CPU execution from sibling-peer runqueue wait).

### Stage 1A (`default` build — A-series SWAR / `slot8` multi-branch arms, `ws_strat.rs`)

| Arm | Mechanism | Exec ms | Ratio vs S [95% CI] | Wins | Verdict |
|---|---|---:|---|---:|---|
| `S` | Stock OSF `spell_out_u16_v2` | 608.27 | 1.0000 | - | baseline |
| `A1` | Direct tape read + packed `2×u16` evac (stock dict) | 609.7 | 1.0055 [0.9759, 1.0360] | 3/5 | neutral |
| `A2` | SWAR 4/8-literal branch tiers + `A1` | 626.6 | 1.0301 [1.0142, 1.0462] | 0/5 | refuted (branch entropy) |
| `A3` | `slot8` + 4 KiB dedup + 2-code pair | 633.8 | 1.0419 [1.0139, 1.0708] | 0/5 | refuted |
| `A4` | `slot8` + 4 KiB dedup + 4-code quad | 630.2 | 1.0361 [1.0165, 1.0562] | 0/5 | refuted |
| `A5` | `slot8` no-dedup + 4-code quad | 620.1 | 1.0194 [1.0076, 1.0313] | 0/5 | refuted (`-16.1 ms` vs `A4` refutes dedup) |

### Stage 1B (`default` build — Zero-bounds-check `[u8; 4112]` window B-series, `ws_zbc.rs`)

| Arm | Mechanism | Exec ms | Ratio vs S [95% CI] | Wins | Verdict |
|---|---|---:|---|---:|---|
| `S` | Stock OSF | 604.16 | 1.0000 | - | baseline |
| `B4` | Stock dict + ZBC window + packed evac | 613.0 | 1.0146 [0.9916, 1.0382] | 1/5 | neutral |
| `B3` | `SelfDesc16` (`[u8; 16]`, byte-15 len) + ZBC + packed evac | 584.9 | **0.9681 [0.9470, 0.9896]** | **5/5** | advance |
| `B1` | `StratDict` (`slot8` 12-insn loop) + ZBC | 595.4 | 0.9855 [0.9331, 1.0408] | 4/5 | test in `jcc32` |
| `B2b` | 2-code `slot8` 8B+8B pair branch (`84.36%`) | 619.9 | 1.0261 [0.9629, 1.0935] | 1/5 | refuted (pair branch) |
| `B2a` | 2-code `slot8` `u128` shift merge | 626.3 | 1.0367 [0.9980, 1.0770] | 0/5 | refuted |

### Stage 1C (`default` vs `JCC-32B` — exposing the `u128` double-store trap & discovering `B3_movups`)

- Under `default`, `B3_fl` (`Vec<u128>` + inline `<=64 B` LONG) measured `0.9315 [0.9016, 0.9624]` (`7/7`, `results/default_seq.json`), **but under `JCC-32B` collapsed to `0.9962 [0.9740, 1.0189]` (`4/7`, `results/jcc32_seq.json`)**.
- `objdump` revealed LLVM scalarized `Vec<u128>` stores into **two 8-byte GPR `mov` stores** (`2 cyc/code` Port-4 limit), whereas passing `&[u8; 16]` by reference (`B3_movups`) emits a **single 16-byte XMM `movups` load + single `movups` store** in a 14-instruction LSD-resident loop (`0x88fa0..0x88fd7`).

#### `JCC-32B` Head-to-Head Screens (5 interleaved rounds × 4 passes, pinned CPU 0)

| Screen | Arm | Exec ms | Ratio vs S [95% CI] | Wins | VmHWM (KiB) |
|---|---|---:|---|---:|---:|
| 1 | `S` | 537.57 | 1.0000 | - | 35,820 |
| 1 | `B1` (`slot8` 2-tier) | 529.37 | 0.9897 [0.9492, 1.0320] | 4/5 | 35,844 |
| 1 | `B3_fl` (`Vec<u128>` 2×8B store) | 541.83 | 0.9927 [0.9635, 1.0228] | 3/5 | 35,824 |
| 1 | **`B3_movups`** (`&[u8; 16]` 1×`movups`) | **514.50** | **0.9536 [0.9301, 0.9777]** | **5/5** | **35,816** |
| 2 | `S` | 515.98 | 1.0000 | - | 35,828 |
| 2 | **`B3_movups`** (1-code LSD loop) | **502.72** | **0.9666 [0.9420, 0.9919]** | **5/5** | **35,824** |
| 2 | `B3_m2` (2-code `as_chunks::<4>`) | 508.50 | 0.9738 [0.9320, 1.0175] | 4/5 | 35,844 |

---

## Stage 2: Dual-Build Multi-Route Confirmation (`B3_movups` vs Stock `S`)

Raw paired round data for every row is archived under [`results/`](results/). Note that `LAZY_FROM_THREADS = 8` in `src/parallel.rs`, so `bz_t2`/`bz_t4`/`owned_t2`/`owned_t4` execute eager `Cells` (acting as negative-control placebos where `OpenCells` is untouched), while `seq`, `pool_t2`, `bz_t8`, and `owned_t8` execute `OpenCells` + OSF.

### Primary `OpenCells` Routes (Wikidata, 209.7 MB per copy)

| Build | Route | Rounds | Metric | Stock `S` | `B3_movups` | Ratio [95% CI] | Wins | Wall Ratio | RSS Ratio | Artifact |
|---|---|---:|---|---:|---:|---|---:|---:|---:|---|
| **`jcc32`** | `seq x1` | 11 | `exec_ms` | 503.06 ms | **491.27 ms** | **0.9618 [0.9411, 0.9829]** | **10/11** | **0.9671** | 0.9996 | `results/b3movups_jcc32_seq_11r.json` |
| **`default`** | `seq x1` | 7 | `exec_ms` | 591.79 ms | **556.22 ms** | **0.9456 [0.9255, 0.9661]** | **7/7** | 0.9723 | 1.0009 | `results/b3movups_default_seq.json` |
| **`jcc32`** | `pool_t2 x4` | 7 | `proc_ticks` | 217.0 | **206.0** | **0.9491 [0.9272, 0.9715]** | **7/7** | **0.9461** | **1.0000** | `results/b3movups_jcc32_pool_t2.json` |
| **`default`** | `pool_t2 x4` | 7 | `proc_ticks` | 246.0 | **238.0** | **0.9568 [0.9405, 0.9734]** | **7/7** | **0.9617** | 1.0003 | `results/b3movups_default_pool_t2.json` |
| **`jcc32`** | `bz_t8 x4` | 7 | `proc_ticks` | 243.0 | **235.0** | **0.9740 [0.9566, 0.9917]** | **6/7** | 1.0081 | 0.9902 | `results/b3movups_jcc32_bz_t8.json` |
| **`default`** | `bz_t8 x4` | 7 | `proc_ticks` | 266.0 | **260.0** | **0.9618 [0.9182, 1.0074]** | **6/7** | **0.9601** | 0.9829 | `results/b3movups_default_bz_t8.json` |
| **`jcc32`** | `owned_t8 x4` | 7 | `proc_ticks` | 402.0 | **370.0** | 0.9713 [0.8638, 1.0923] | 3/7 | 0.9634 | 0.9936 | `results/b3movups_jcc32_owned_t8.json` |
| **`default`** | `owned_t8 x4` | 7 | `proc_ticks` | 355.0 | 353.0 | 0.9975 [0.9570, 1.0397] | 4/7 | 1.0092 | 0.9938 | `results/b3movups_default_owned_t8.json` |

*(Note: an earlier 7-round `jcc32 seq` run `results/b3movups_jcc32_seq.json` hit a single-round hypervisor steal spike of `S=785.6 ms` giving `0.9493 [0.8328, 1.0822]`, 4/7; retained transparently alongside the clean 11-round confirmation above.)*

### Negative-Control Placebos (`t < LAZY_FROM_THREADS = 8`, runs eager `Cells`, not `OpenCells`)

- `jcc32 bz_t4 x4`: `1.0083 [0.9791, 1.0384]` (`342` vs `339` ticks), `jcc32 owned_t4 x4`: `1.0030 [0.9837, 1.0226]` (`445` vs `442` ticks) — confirms the speedup originates strictly in `OpenCells` OSF spelling.

### Synthetic Guard Corpora (`seq` pinned CPU 0, 5 rounds × 4 passes)

| Corpus | `jcc32` Exec Ratio [95% CI] | `default` Exec Ratio [95% CI] | RSS Ratio (`jcc32`) |
|---|---|---|---:|
| `text_like x8` | **0.9727** [0.8862, 1.0675] (3/5) | **0.9458** [0.8807, 1.0156] (5/5) | 0.9896 |
| `stress_900k x8` | **0.9591** [0.9062, 1.0151] (4/5) | **0.9489** [0.8940, 1.0072] (4/5) | 1.0088 |
| `semi_rand x8` | 1.0078 [0.9709, 1.0461] (2/5) | 1.0342 [0.9773, 1.0943] (1/5) | 0.9967 |
| `periodic_mix x64` | 1.0252 [0.9223, 1.1396] (2/5) | 1.0391 [0.9115, 1.1846] (3/5) | 0.9954 |

---

## Exact `JCC-32B` Stage-Level Paid-Cost Attribution (`stage_attr.py`)

5 interleaved rounds × 4 passes on pinned CPU 0, instrumenting only per-block outer boundaries (`~0.03 ms` total overhead), archived in [`results/jcc32_stage_attr.json`](results/jcc32_stage_attr.json):

| Stage | Stock `S` (ms) | `B3_movups` (ms) | Delta (ms) | Ratio |
|---|---:|---:|---:|---:|
| `seal_ms` (dict build + band remap) | 15.03 | 17.96 | **+2.94** | 1.1954 |
| `phase1_ms` (out-tail tour chase) | 48.58 | 48.15 | -0.42 | 0.9913 |
| `spell_pre_ms` (pre-evac spelling) | 66.44 | **51.73** | **-14.72** | **0.7785** |
| `evac_copy_ms` (tape evacuation) | 3.27 | **1.64** | **-1.63** | **0.5013** |
| `spell_post_ms` (post-evac spelling) | 24.72 | 24.01 | -0.71 | 0.9712 |
| **`spell_total_ms` (`pre + evac + post`)** | **94.24** | **78.05** | **-16.18** | **0.8283** |
| **`seal_plus_spell_ms` (net paid)** | **109.26** | **96.06** | **-13.21** | **0.8791** |
| Whole-decoder `wall_ms` | 502.18 | 488.86 | **-13.32** | **0.9735** |
| Whole-decoder `exec_ms` | 499.20 | 487.27 | **-11.93** | **0.9761** |

The net paid stage delta (`-13.21 ms`) accounts for `99.2%` of the whole-decoder wall delta (`-13.32 ms`).

---

## Quantified Next Actions for Production Integration & i9 Evaluation

Two clean, zero-risk refinements fall directly out of the stage attribution before porting into `src/open/` under a production claim:
1. **Eliminate the `+2.94 ms` `seal_ms` tax:** `B3_movups` scans all `~200k` `bands` per block solely to relocate the `~0.2%` `LONG` band codes above `cut_long`. Recording `long_band_indices: Vec<u32>` during the seal loop remaps only `LONG` bands (`O(#long_bands)` instead of `O(#bands)`), recovering `~2.9 ms`.
2. **Match `spell_post_ms` to `spell_pre_ms`'s 1-code LSD loop:** `spell_pre_ms` gained `-22.2%` with the 14-instruction 1-code loop, while `spell_post_ms` used a 2-code unrolled loop (`-2.9%`). Unifying `spell_evac_movups` on the 1-code loop is expected to recover another `~4–5 ms` on the `30.6%` evacuated tail.
3. **Target hardware evaluation:** Port `SelfDesc16` + `spell_selfdesc16_movups` into `src/open/` under a dedicated production claim and evaluate on i9-10900K (whole-block pool + `BzReader` + Text/Wikidata/Runs guards).

---

## Reproduction

```bash
# Build & Gate-0 verify Stock S and B3_movups under JCC-32B (from repo root):
python3 research/composition-probes/width-stratified-swar-osf-spell/stage2_confirm.py build jcc32 S B3_movups
python3 research/composition-probes/width-stratified-swar-osf-spell/stage2_confirm.py verify /path/to/wikidata.bz2 jcc32 S B3_movups

# Run 11-round paired JCC-32B seq confirmation and JCC-32B stage attribution:
python3 research/composition-probes/width-stratified-swar-osf-spell/stage2_confirm.py route /path/to/wikidata.bz2 jcc32 B3_movups seq 1 11 4 /tmp/seq.json
python3 research/composition-probes/width-stratified-swar-osf-spell/stage_attr.py /path/to/wikidata.bz2 /tmp/stage_attr.json
```
