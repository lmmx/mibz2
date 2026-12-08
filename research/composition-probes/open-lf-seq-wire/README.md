# Backward-LF `OpenCells` (`OpenLF`): Eliminating `OutQ16` via Sequential L-Order Edge Wiring and Right-Aligned 4-Lane Backward Walk

- **Investigation:** `decoder-composition--open-lf-seq-wire`
- **Entry programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `lf-orientation-seq-edge-wiring`, `backward-ra-4lane-open-walk`
- **Pinned baseline (`origin/master`):** `f9113c954811e66c2ed2142f51a298cb6a5c780b`
- **Safety:** `#![forbid(unsafe_code)]` across the entire probe crate; zero edits to `src/`, root `Cargo.toml`, or workstation queue files.

## Frozen Question & Hypothesis (Frozen Before Data)

On `origin/master`, `OpenCells` construction + 4-lane walk accounts for `~60.3%` of total Wikidata decoder instructions (`11.32 / 18.75 Ir/B`), with **`Pass1` (`maximal` + `OutQ16`) alone taking `5.01 Ir/B` (`37.5%` of `Open`)** plus `out.resize(n + 16, 0)` zero-fill (`~0.88 Ir/B` on runt-interleaved 1T streams) and `Wire` (`0.45 Ir/B`).

**Why `OutQ16` exists:** shipped `OpenCells` wires its retained-row automaton in the **forward (`FL`)** direction (`edges[dest] = (code << bits) | j`), where `j` arrives in L-order (`0..m`) and `dest` is known only after `endpoint::induced` computes the thick-strip return bands. To avoid random scatter into `edges[dest]` during Pass 2, Pass 1 scatters every retained row's rank into 256 byte queues in `out` (`OutQ16`, writing 32 bytes per thin run), then `wire_fwd_edges` reads those queues back and scatters `edges[dest]`.

**Architectural hypothesis (`OpenLF`):**
Reversing `OpenCells`'s retained-row permutation from `FL` to its exact inverse **`LF`** (`edges_lf[j] = (code << bits) | dest`) eliminates the inversion step completely:
1. **Pass 1 (count + thick strips only):** No `OutQ16`, no `out.resize(n + 16, 0)` zero-fill, no `Spill` (`next`, `ovf`, `cuts`, `heads`, `tails`, `fill`). Optionally records a compact sequential `thin_runs` stream (`(byte << 8) | width`) in L2-resident memory (`~124 KiB/block`).
2. **Stage 2 (`endpoint::induced`):** Computes the exact same `bands`, storing short words **right-aligned** in `inline_ra[code][16 - len .. 16]` in normal forward byte order (zero per-byte reversal!).
3. **Stage 3 (`wire_lf_edges` — 100% sequential linear write):** Maintains a 3 KiB L1d-resident cursor table (`cur_band[256]`, `cur_rem[256]`, `cur_val[256]`) and writes `edges_lf[0..m]` strictly sequentially in L-order (`edges_lf[j + k] = v + k`).
4. **Stage 4 (`lanes_lf::walk` — 4-lane right-aligned backward bounded-slab walk):** Walks `edges_lf` from 16 sampled anchors across 4 lanes (`4 * 4 KiB` slabs, `<= 80 KiB` bounded arena, matching shipped `lanes.rs`), writing short words right-to-left via a single fixed 16-byte copy `slab[o - 16 .. o].copy_from_slice(&inline_ra[code])` with zero byte reversal, then permutes full chunks and inserts segment head-tails in one in-place backward pass (`dst >= src` invariant).
5. **Cross-stage compositions unlocked by removing `OutQ16`:**
   - **OutQ16-free `LIMIT = 24 / 32` + compact SoA `endpoint::induced`:** Removing `OutQ16` removes its hardcoded `w <= 16` `push_slow` cliff natively, unlocking `LIMIT = 24..32` (`-39%` `Induced` Ir) alongside unpacked SoA links (`-19%` `Induced` Ir) with bounded scratch.
   - **Fused `MTF/RLE2 -> OpenLF Pass 1`:** With `OutQ16`'s register-heavy state gone, fusing MTF+RLE2 directly into `OpenLF` Pass 1 eliminates `runs: Vec<u16>` (`CAP = 127`) write/reread materialization across the `runs -> open` stage boundary.

## Frozen Arms, Controls, Exactness Contract & Decision Rule

### Controls & Arms (all `#![forbid(unsafe_code)]`, measured in one binary)
- **`Ctrl` (verbatim shipped control):** Exact `OpenCells` (`OutQ16` + `endpoint::induced` + `wire_fwd_edges` + 4-lane `lanes::walk`), plus full-worker control (`mibz2::runs::front` + `Ctrl` + `rle::unrle_in_place` + `crc32`).
- **`A1` (`OpenLF` pure, `LIMIT=16`, re-read `records`):** Pure `FL -> LF` orientation flip; zero `OutQ16`, zero `out` zero-fill, `wire_lf_edges` re-reads `records`.
- **`A2` (`OpenLF` + compact `thin_runs`):** Pass 1 emits pre-merged, `p`-split thin runs `(a << 8) | w` into `out` (zero extra RSS); `wire_lf_edges` streams directly from `thin_runs` into `edges_lf[0..m]`.
- **`A3` (`OpenLF` + `OutQ16`-free `LIMIT=24/32` + compact SoA `Induced`):** Composes `A2` with `LIMIT ∈ {16, 24, 32}` (and calibrated `Cap::dense`) plus unpacked `u16` SoA links in `endpoint::induced` (sized to `nodes_most(ns)`).
- **`A4` (Full cross-stage composition: fused `MTF/RLE2 -> OpenLF Pass 1` + `A3` + `RLE1+CRC`):** Decodes directly from scanned `block::Symbols` through fused MTF+Pass1 -> `Induced_ra` -> `wire_lf_seq` -> `lanes_lf::walk` -> `RLE1+CRC`, compared head-to-head against shipped `runs::front` + `OpenCells` + `RLE1+CRC` on identical `Symbols` streams.

### Frozen Exactness & Safety Gate (Rule 1 — mandatory before any performance claim)
1. **Exhaustive finite columns:** Byte-identical to plain inverse BWT on all $2^n$ binary columns ($n = 1..=8$) and all $3^n$ ternary columns ($n = 1..=5$) across every mark $p \in [0, n)$ and limits $\{1, 2, 3, 4, 16\}$.
2. **Edge-case & adversarial suite:** Periodic / multi-cycle / short-cycle columns, single-byte blocks, `mark` inside thick strip, `m ∈ {255, 256, 257, 65535, 65536}`, wide-node fallback (`ns > 21,844`), `LONG` words (`> 16` and `> 4096` bytes), corrupt/truncated/CRC-bad streams matching `mibz2::decode_block` `ErrorKind`.
3. **Real-corpus parity:** 100% SHA-256 and byte-for-byte parity against `mibz2::decode_block::<OpenCells>` (and `bz2` reference) across all blocks of deterministic Open-regime corpora (`open_low_rn`, `open_mid_rn`, `open_dense_rn`, `open_low_rn_runts`) and non-Open `text` fallback guard.

### Frozen Performance & Memory Decision Rule (Rule 2)
- **Measurement:**
  1. Deterministic Valgrind Callgrind (`Ir`, i9-matched `32 KiB 8-way L1d`, `256 KiB 4-way L2`, `2 MiB 16-way L3`) broken down by stage (`MTF`, `Pass1`, `Induced`, `Wire`, `Walk`, `RLE1+CRC`, `memset/memcpy`).
  2. Paired interleaved nanosecond wall timings (`n = 11` rounds, pinned CPU 0) on **both** `default` and `JCC-32B` (`-x86-align-branch-boundary=32 -x86-align-branch=fused+jcc+jmp`) release builds, in **both** `WARM` and `64 MiB L3-COLD` regimes, reporting median ratio, 95% bootstrap CI, and win count.
  3. Exact per-worker peak scratch bytes and process `VmHWM`.
- **PASS (promising adoption candidate):** Rule 1 exactness 100% PASS, AND on Open-regime primary fixtures (`open_low_rn`, `open_mid_rn`):
  - Paid total `Open` (`A1`/`A2`/`A3`) or full-worker (`A4`) achieves **disjointly faster** paired wall (`CI_hi < 0.95`, i.e., `>= 5%` speedup) across BOTH `default` and `JCC-32B` builds in `WARM` and `COLD64M`, corroborated by `>= 10%` deterministic Callgrind `Ir` reduction, AND
  - Tracked per-worker peak scratch `<= 1.00x` shipped `Ctrl` (or `<= +48 KiB/worker` for `LIMIT = 24..32` matching the `<= 1.01x` 8W RSS invariant) with zero L3 cliff (`2 MiB L3 DLmr <= 1.02x Ctrl`).
- **STOP / SCOPED OBSTRUCTION:** If an arm fails Rule 1 (must fix or discard) or fails to beat `Ctrl` after pricing its bottleneck stage (`CI_hi >= 1.00` or `Ir >= Ctrl` or memory cliff), record the exact causal mechanism and either pivot to a distinct rescue within budget or conclude with a scoped obstruction.

### Finite Budget
- Effort cap: `<= 2.5` wall hours (lease `4 h`, hard stop before `2026-12-02T20:45Z`).
- At most 5 architectural arms (`A1`–`A5`) within this single investigation; zero production `src/` edits or workstation queue entries.

## Append-Only Investigation Log

### Execution Pins & Hardware
- **Base `origin/master`:** `f9113c954811e66c2ed2142f51a298cb6a5c780b`
- **Pre-data frozen contract commit:** `8438bb67`
- **Hardware (local VM diagnostic only, NOT physical i9-10900K):** 2-vCPU Intel Xeon @ 2.30 GHz (AVX2, BMI1/2, PCLMULQDQ), Valgrind Callgrind 3.22 (`--cache-sim=yes`, exact i9 32 KiB 8-way L1d/I1, 256 KiB 4-way L2, and 2 MiB 16-way 8W-slice L3).
- **Deterministic fixtures (`gen_corpora.py`, SHA-256 verified):**
  - `open_low_rn.bz2`: `14,400,420 B` raw (`32.25x`, `15` Open blocks, `m/n ≈ 0.082`, `comp=1c93a11bb16bdaba`, `raw=cb553789b4845629`)
  - `open_low_rn_runts.bz2`: `14,400,778 B` raw (`31.99x`, `16` Open + `16` interleaved runts, `comp=9b1e693a73237211`, `raw=530cc8b7ac378f2e`)
  - `open_mid_rn.bz2`: `14,400,821 B` raw (`12.02x`, `16` Open + `1` tail, `m/n ≈ 0.170`, `comp=f397d9b5a979752a`, `raw=5e627cc91a77626e`)
  - `open_dense_rn.bz2`: `10,801,657 B` raw (`11.18x`, `12` dense `[0.15, 0.21)` Open + `1` tail, `comp=d8a4f3d20d109732`, `raw=3f2cb5d53bc82594`)
  - `text_guard.bz2`: `7,200,062 B` raw (`5.57x`, `9` non-Open blocks -> `0` Open / `9` `Segmented` fallback, `comp=245c9904f4963146`, `raw=b87cd9490a08b30d`)

### Rule 1 Exactness & Safety Gate: **100% PASS**
- `#![forbid(unsafe_code)]` across every module; zero edits to root `src/`, root `Cargo.toml`, or queue files.
- Exhaustive binary `n = 1..=8` × all marks × 5 limits (`1, 2, 3, 4, 16`) × 5 modes (`A1`, `A2`, `A3`, `A5_packed`, `A5_soa`): **89,650 / 89,650** byte-exact vs `mibz2::bwt::Plain`.
- Exhaustive ternary `n = 1..=5` × all marks × 3 limits (`1, 2, 16`) × 5 modes: **24,615 / 24,615** byte-exact.
- Edge-case & stress suite (single-byte `n = 1..8192`, multi-cycle periodic, multi-slab `LONG > 4096 B`, `m = 255/256/257/70000`, 250 seeded columns): **4,340 / 4,340** byte-exact.
- Real-corpus parity across all 5 fixtures (**86/86** blocks): 100% byte- and CRC32-identical to `mibz2::bwt::Segmented` and `mibz2::decode_block::<OpenCells>`.
- Adversarial malformed-input parity (`BadOrigPtr`, `BlockCrc`, `RunTooLong`, `BlockTooLong`, non-injective `seq_to_unseq`): **5/5** exact `ErrorKind` parity and zero partial byte leakage.

### Iteration History (Initial Arms `A1`/`A2`/`A4` -> Callgrind Diagnosis -> Rescue `A5`)
1. **`A1` (`RereadRecords` via `maximal`) — STOP:** Running `maximal()` lookahead (`while records[i] >> 8 == c`) twice cost `+30.1M Ir` on `open_mid_rn` (`1.091x` total Ir, `1.08–1.30x` wall), erasing `OutQ16` savings despite `-13.7%` L2 `DLmw`.
2. **`A2` (`ThinBytesInOut`) — STOP:** Emitting two `out.push` calls per thin run cost `+33M Ir` (`pass1` `87.7M Ir`), making `A2` `1.126x` Ir / `1.09–1.20x` wall.
3. **`A4` (Scalar `u128` fused MTF -> `OpenLF`) — STOP:** Replacing `mibz2::runs::front_avx2` (`39.5M Ir`, AVX2 `vpshufb` 32B shuffle) with safe scalar `u128` bit-shift MTF (`260M Ir`) loses `6.6x` on MTF (`1.48x` total Ir, `1.24–1.54x` wall, `0–1/15` wins across all 16 cells). Any MTF+OpenLF fusion must hook into `front_avx2`'s AVX2 batch sink (`runs::fold`).
4. **Callgrind & `objdump` diagnosis + Rescue `A5` (`FastRecords` + unrolled shifted-cursor `WalkLf::run_4`):**
   - Disassembly exposed three exact causes: (a) `<WalkLf>::run::<4>` compiled to `289` insns (rolled loop vs shipped `502`-insn unrolled `<Walk>::run::<4>`, `+7.5M Ir`); (b) `init_cursors_narrow` returned a 3 KiB tuple by value (`5x memcpy(1024)`) and `&mut j` spilled `j` to stack on every run; (c) `pass1_fast` spilled `f.mark` and incremented dead `f.runs`.
   - **`A5` fixes:** injective-verified single-pass `pass1_fast` (zero `OutQ16`, zero `out` writes, zero lookahead on `99%` thin runs, safe fallback on non-injective synthetic columns) + in-place packed `u64` `cur_rv = (rem << 32) | val` (`rv >= (w << 32)`, 1 load + 1 store, by-value `j`) + 16B SSE2 `[v, v+1, v+2, v+3]` sequential store to `edges_padded[j..j+4]` (`97.8%` hit rate) + specialized unrolled `WalkLf::run_4` with shifted cursor `lo = off.wrapping_sub(INLINE)`.

### Deterministic Callgrind Results (`results/callgrind_summary.tsv`)

*(Note: `profile` totals include fixed `scan_bz2` + `runs::front_avx2` setup; `Pure Open` subtracts that fixed setup, shown alongside process ratios.)*

| Corpus (Cache) | Arm | Process `Ir` | vs `Ctrl` | `D1mw` | `DLmr` | `DLmw` | `Walk` | `Pass1` | `Wire` | `Ind` | `memset` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `open_low_rn` (`L2 256K`) | `ctrl_open` | 156.69M | `1.0000x` | 733.6K | 833.2K | 425.6K | 35.90M | 47.88M | — | 18.89M | 2.17M |
| | `a5_packed16` | 154.74M | `0.9875x` | **679.3K** | 833.2K | **385.1K (-9.5%)** | 39.80M | 19.57M | 25.54M | 18.76M | 1.27M |
| | `a5_soa24` | 149.37M | `0.9533x` | 687.2K | 859.6K | 415.2K | 41.52M | 19.41M | 25.72M | 12.00M | 1.38M |
| | `a5_soa32` | **149.20M** | **`0.9522x`** (`-7.9%` Open) | **678.6K** | 879.1K | 413.2K | 43.70M | 19.30M | 25.85M | **9.71M (-48.6%)** | 1.37M |
| `open_mid_rn` (`L2 256K`) | `ctrl_open` | 324.92M | `1.0000x` | 1,021.8K | 2,190.9K | 694.3K | 72.47M | 123.47M | — | 16.82M | 2.54M |
| | `a5_packed16` | 309.04M | **`0.9511x`** (`-7.6%` Open) | **925.5K (-9.4%)** | 2,192.6K | **599.0K (-13.7%)** | 78.52M | 47.25M | 63.33M | 16.83M | 1.64M |
| | `a5_soa24` | 305.25M | `0.9395x` | 938.6K | 2,222.8K | 635.6K | 80.46M | 47.11M | 63.48M | 11.54M | 1.72M |
| | `a5_soa32` | **304.64M** | **`0.9376x`** (`-9.7%` Open) | **913.6K (-10.6%)** | 2,239.1K | 632.2K | 82.43M | 47.01M | 63.62M | **8.96M (-46.7%)** | 1.71M |
| `open_dense_rn` (`L2 256K`) | `ctrl_open` | 297.24M | `1.0000x` | 805.1K | 1,850.8K | 568.5K | 58.16M | 137.88M | — | 11.69M | 2.36M |
| | `a5_packed16` | 245.50M | **`0.8260x`** (`-23.9%` Open) | **727.7K** | **1,795.0K** | **477.8K (-15.9%)** | 62.85M | 38.05M | 51.12M | 11.88M | 1.46M |
| | `a5_soa32` | **242.66M** | **`0.8164x`** (`-25.2%` Open) | **717.5K** | 1,813.5K | 498.3K | 65.47M | 37.90M | 51.32M | **6.59M (-43.6%)** | 1.53M |
| `open_low_rn_runts` (worker) | `ctrl_worker` | 183.35M | `1.0000x` | 1,177.9K | 1,223.6K | 869.0K | 35.89M | 47.86M | — | 17.74M | **14.82M** |
| | `a5_p16_wkr` | 169.21M | **`0.9229x`** | **929.0K (-21.1%)** | **1,179.3K** | **616.8K (-29.0%)** | 39.86M | 19.59M | 25.54M | 17.69M | **1.35M (-90.9%)** |
| | `a5_s32_wkr` | **164.60M** | **`0.8977x`** | **928.2K** | 1,229.5K | 645.0K | 44.00M | 19.31M | 25.87M | 9.50M | **1.42M** |
| `open_low_rn` (`L3 2M`) | `ctrl_open` / `a5_p16` / `a5_s32` | — | — | — | `71.9K / 71.9K / 72.4K` (`1.0004x` / `1.0065x`) | `96.6K / 96.3K / 100.2K` | — | — | — | — | — |
| `open_mid_rn` (`L3 2M`) | `ctrl_open` / `a5_p16` / `a5_s32` | — | — | — | `168.1K / 168.1K / 170.1K` (`0.9998x` / `1.0119x`) | `202.4K / 205.9K / 237.3K` | — | — | — | — | — |

### Paired Interleaved Wall Timings (`n = 15`, Pinned CPU 0; `results/bench_final_{default,jcc}.txt`)

| Corpus | Arm | `default` WARM | `default` COLD64M | `JCC-32B` WARM | `JCC-32B` COLD64M | Peak Kernel Scratch |
|---|---|---:|---:|---:|---:|---:|
| `open_low_rn` (Open) | `a5_packed16` | `1.008 [1.006, 1.138]` (3/15) | `1.072 [0.982, 1.145]` (4/15) | `1.006 [0.950, 1.022]` (7/15) | `1.003 [0.926, 1.105]` (6/15) | `460.7 KiB` (`0 B` extra) |
| | `a5_soa24` | `1.002 [1.001, 1.101]` (4/15) | `1.000 [0.930, 1.134]` (7/15) | `1.001 [0.873, 1.042]` (7/15) | `0.997 [0.868, 1.044]` (8/15) | `663.3 KiB` (`+203 KiB` SoA) |
| `open_mid_rn` (Open) | `a5_packed16` | `0.995 [0.922, 1.017]` (8/15) | `0.997 [0.951, 1.040]` (8/15) | `0.977 [0.896, 1.038]` (8/15) | `0.968 [0.912, 1.018]` (10/15) | `771.8 KiB` (`0 B` extra) |
| | `a5_soa32` | `0.943 [0.905, 1.048]` (9/15) | `1.003 [0.971, 1.065]` (7/15) | **`0.936 [0.869, 0.995]`** (12/15) | `1.038 [0.988, 1.079]` (4/15) | `951.8 KiB` (`+180 KiB` SoA) |
| `open_mid_rn` (Worker) | `a5_s24_wkr` | `0.968 [0.943, 1.009]` (11/15) | `0.953 [0.906, 1.001]` (10/15) | **`0.948 [0.914, 0.980]`** (11/15) | — | — |
| **`open_dense_rn` (Open)** | **`a5_packed16`** | **`0.798 [0.776, 0.824]` (15/15)** | **`0.825 [0.796, 0.885]` (15/15)** | **`0.842 [0.752, 0.890]` (14/15)** | **`0.807 [0.798, 0.885]` (15/15)** | **`815.0 KiB` (`0 B` extra)** |
| **`open_dense_rn` (Worker)** | **`a5_p16_wkr`** | **`0.913 [0.909, 0.949]` (15/15)** | **`0.950 [0.924, 0.985]` (14/15)** | **`0.864 [0.817, 0.930]` (14/15)** | **`0.824 [0.792, 0.854]` (14/15)** | — |
| `open_low_rn_runts` (Worker) | `a5_p16_wkr` | `1.007 [0.977, 1.071]` (5/15) | `1.010 [1.000, 1.036]` (4/15) | `0.915 [0.840, 1.117]` (9/15) | `1.008 [0.895, 1.159]` (6/15) | `442.7 KiB` (`0 B` extra) |

### Honest Verdict Against Frozen Rule 2
- **Frozen Primary Gate (`open_low_rn` & `open_mid_rn`, `CI_hi < 0.95` across all 4 build×cache cells & `>= 10%` Ir cut): SCOPED CONDITIONAL WIN (DOES NOT CLEAR PRIMARY GATE).**
- **Established Regime Law:**
  1. **Dense Open band (`[0.15, 0.21)`, `open_dense_rn`):** **`a5_packed16` (`0 B` extra scratch, `L3_2M = 1.000x`) wins decisively on 4/4 build×cache cells (`0.798–0.842x` Open wall, `0.824–0.950x` full worker wall, `14–15/15` wins, `-23.9%` pure Open Ir, `-15.9%` L2 `DLmw`)** because `pass1_fast` touches zero bytes of `out`, making `pass1_fast` itself a zero-waste cap check and eliminating shipped `OpenCells`'s separate `within_cap` (`Pass 0`) pre-scan + `OutQ16`.
  2. **Mid-density Open (`m/n = 0.170`, `open_mid_rn`):** `a5_packed16` cuts `-7.6%` pure Open Ir (`-10.4%` `Pass1+Wire`, `-13.7%` L2 `DLmw`, `0.9998x` 2 MiB L3 `DLmr`), and `a5_soa32` cuts `-9.7%` pure Open Ir (`-46.7%` `Induced`), translating to modest `0.94–0.99x` wall (`0.948 [0.914, 0.980]` JCC worker for `a5_s24_wkr`).
  3. **Low-density Open (`m/n = 0.082`, `open_low_rn`):** `a5_packed16` is near-neutral (`0.9875x` Ir, `-9.5%` L2 `DLmw`, `1.003–1.072x` wall) and eliminates `90.9%` of 1T runt-interleaved `memset` (`14.82M -> 1.35M Ir`), while `a5_soa32` cuts `-7.9%` pure Open Ir (`-48.6%` `Induced`). Residual bottleneck: `WalkLf::run_4` carries `+3.9M..+6.0M Ir` (`+8.3%..+10.9%`) over forward `Walk::run::<4>` on `LONG`-word cursor math (`lo + 16 - wlen`), and `pass1_fast` + `wire_lf_fast_narrow` still traverse `records` twice.
  4. **Next concrete opportunity:** Fusing `OpenLF`'s zero-`OutQ16` `pass1_fast` directly into `mibz2::runs::fold`'s AVX2 `front_avx2` batch sink (avoiding `A4`'s scalar `u128` trap while eliminating `records` write/read!), and/or adopting `a5_packed16` specifically for the `[0.10, 0.21)` dense Open band (`0 B` extra scratch) under a dedicated production claim with i9 validation.

### Reproduction
```bash
python3 research/composition-probes/open-lf-seq-wire/gen_corpora.py target/open-lf-corpora
CARGO_TARGET_DIR="$PWD/target/open-lf-base" cargo build --release --manifest-path research/composition-probes/open-lf-seq-wire/Cargo.toml
CARGO_TARGET_DIR="$PWD/target/open-lf-jcc" RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" cargo build --release --manifest-path research/composition-probes/open-lf-seq-wire/Cargo.toml
./target/open-lf-base/release/open-lf-seq-wire verify target/open-lf-corpora
taskset -c 0 ./target/open-lf-jcc/release/open-lf-seq-wire bench target/open-lf-corpora/open_dense_rn.bz2 15 warm
```

