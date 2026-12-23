# Factorial Composition Design & Pre-Registration (`bench-factorial-stack-i9`)

Frozen before data collection, 21 December 2026. Plan: [`bench/cooperative/bench-factorial-stack-i9.json`](../../../bench/cooperative/bench-factorial-stack-i9.json). Machine-readable predictions: [`i9/prediction.json`](i9/prediction.json). Calibration record: [`research/cost-map/calibration-record-2026-12-20.md`](../../cost-map/calibration-record-2026-12-20.md).

## 1. Admitted & Dropped Factors

Base features held ON in every arm: `par-fused,worker-kernel-stack` (`#3772`).

**Dropped before freezing:** `F = atlas-fused-seal-wire` (`D5`) is held **OFF** in all 16 factorial arms (its Cargo feature stays intact for `#3814` compatibility). On physical i9 (`bench-atlas-stack-i9`, bundle `atlas-stack-i9/run-20261221T021321Z.tar.gz`, `origin/evidence` `ff21a06c1dba`), `pf_wk_d5` regressed `+1.75%` default (`1.0175 [0.9938, 1.0418]`) and `+2.09%` jcc32 (`1.0209 [0.9976, 1.0448]`), with `cycles 1.0132 / 1.0178` and `LLC-load-misses 1.0391 / 1.0425`.

| Factor | Cargo Feature | Source | Stage / Same-Loop Merge | Evidence |
|---|---|---|---|---|
| **`R`** | `retained-ranks` | `#3812` / `#3824` | Pass 1 + `elim_construct` | i9 PASS (`default 0.97594`, `jcc32 0.9607`) |
| **`B`** | `atlas-elim-bm8` | `#3814` / `#3835` | `elimination` (merges with `P` as `H33`) | i9 win (`D1+D9`: `0.9905 D / 0.9820 J`) |
| **`S`** | `atlas-settle-v6` | `#3814` / `#3835` | `spell_settle` (`CRC/RLE1`) | i9 win (`0.9833 D / 0.9888 J`) |
| **`M`** | `atlas-magic-avx2` | `#3814` / `#3835` | `magic_scan` | i9 win (`0.9858 D / 0.9847 J`) |
| **`X`** | `spell-xmm8` | `#3821` | `spelling` (merged into `P6`) | Kernel near-tie (`0.988x D / 0.996x J`) |
| **`P`** | `elim-pair33` | `#3823` | `elimination` (`P33` if `B=0`, `H33` if `B=1`) | Kernel near-tie as `H33` (`0.9985x D`) |

## 2. Frozen `2^(6-2)_IV` Design (16 Arms × 2 Builds = 32 Interleaved Arms)

- **Defining relation:** `I = R·B·M·X = R·B·S·P = S·M·X·P` (Resolution IV; every main effect is clear of all 2-factor interactions).
- **Base columns** (Yates order `idx = R + 2B + 4S + 8M`): `1 = R`, `2 = B`, `3 = S`, `4 = M`.
- **Generators:** `X = R ^ B ^ M`, `P = R ^ B ^ S` (`arm00_BASE` is all-OFF; `arm15_RBSMXP` is all-ON).

| idx | Arm | R | B | S | M | X | P | Features (beyond `par-fused,worker-kernel-stack`) |
|--:|---|:-:|:-:|:-:|:-:|:-:|:-:|---|
| 0 | `arm00_BASE` | 0 | 0 | 0 | 0 | 0 | 0 | *(none)* |
| 1 | `arm01_RXP` | 1 | 0 | 0 | 0 | 1 | 1 | `retained-ranks,spell-xmm8,elim-pair33` |
| 2 | `arm02_BXP` | 0 | 1 | 0 | 0 | 1 | 1 | `atlas-elim-bm8,spell-xmm8,elim-pair33` (`H33`) |
| 3 | `arm03_RB` | 1 | 1 | 0 | 0 | 0 | 0 | `retained-ranks,atlas-elim-bm8` |
| 4 | `arm04_SP` | 0 | 0 | 1 | 0 | 0 | 1 | `atlas-settle-v6,elim-pair33` |
| 5 | `arm05_RSX` | 1 | 0 | 1 | 0 | 1 | 0 | `retained-ranks,atlas-settle-v6,spell-xmm8` |
| 6 | `arm06_BSX` | 0 | 1 | 1 | 0 | 1 | 0 | `atlas-elim-bm8,atlas-settle-v6,spell-xmm8` |
| 7 | `arm07_RBSP` | 1 | 1 | 1 | 0 | 0 | 1 | `retained-ranks,atlas-elim-bm8,atlas-settle-v6,elim-pair33` (`H33`) |
| 8 | `arm08_MX` | 0 | 0 | 0 | 1 | 1 | 0 | `atlas-magic-avx2,spell-xmm8` |
| 9 | `arm09_RMP` | 1 | 0 | 0 | 1 | 0 | 1 | `retained-ranks,atlas-magic-avx2,elim-pair33` |
| 10 | `arm10_BMP` | 0 | 1 | 0 | 1 | 0 | 1 | `atlas-elim-bm8,atlas-magic-avx2,elim-pair33` (`H33`) |
| 11 | `arm11_RBMX` | 1 | 1 | 0 | 1 | 1 | 0 | `retained-ranks,atlas-elim-bm8,atlas-magic-avx2,spell-xmm8` |
| 12 | `arm12_SMXP` | 0 | 0 | 1 | 1 | 1 | 1 | `atlas-settle-v6,atlas-magic-avx2,spell-xmm8,elim-pair33` |
| 13 | `arm13_RSM` | 1 | 0 | 1 | 1 | 0 | 0 | `retained-ranks,atlas-settle-v6,atlas-magic-avx2` |
| 14 | `arm14_BSM` | 0 | 1 | 1 | 1 | 0 | 0 | `atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2` |
| 15 | `arm15_RBSMXP` | 1 | 1 | 1 | 1 | 1 | 1 | all 6 flags (`H33` + `P6-xmm8`) |

### Two-Factor Interaction Alias Sets (all 7 physically interesting 2FIs separated)

1. `RB = MX = SP` — adjacent constructor (`R`) -> elimination (`B`)
2. `RM = BX` — `M` LLC increase vs `R` L2 savings
3. `BP = RS` — merged same-loop `H33` vs standalone `B` / `P33`
4. `BM = RX` — `BM8` elim vs `M` LLC
5. `RP = BS` — `retained-ranks` + `pair33`
6. `SM = XP` — `settle-v6` LLC drop vs `M` LLC increase
7. `SX = MP` — both inside `out_tail_tour.rs`

Two remaining 3FI/4FI orthogonal columns (`BMS = RXP`, `RMS = BXP`) serve as noise checks.

## 3. Pre-Registered Predictions (`COMPOSITION_OVERLAP_ALPHA = 0.1641`)

Wikidata ×4 (`838,800,784 B`), 10T unpinned (`10t_par_fused`):

| Metric | `default` (`plan_base=105.223 ms`, `i9_base=101.27 ms`) | `jcc32` (`plan_base=106.143 ms`, `i9_base=101.54 ms`) |
|---|---:|---:|
| `R` main (`plan_ovlp` / `emp_i9_ovlp`) | `-3.92% / -2.02%` | `-4.18% / -3.29%` |
| `B` main (`plan_ovlp` / `emp_i9_ovlp`) | `-0.70% / -0.88%` | `-0.59% / -1.48%` |
| `S` main (`plan_ovlp` / `emp_i9_ovlp`) | `-0.13% / -1.40%` | `-0.14% / -0.94%` |
| `M` main (`plan_ovlp` / `emp_i9_ovlp`) | `-1.21% / -1.19%` | `-1.25% / -1.28%` |
| `X` main (`plan_ovlp` / `emp_i9_ovlp`) | `-0.16% / -0.18%` | `-0.05% / -0.06%` |
| `P` main (`plan_ovlp` / `emp_i9_ovlp`) | `+0.01% / 0.00%` | `+0.08% / +0.19%` |
| `arm15_RBSMXP` `plan_naive` ratio | `0.9270` | `0.9266` |
| `arm15_RBSMXP` `plan_ovlp` ratio | `0.9390` | `0.9387` |
| `arm15_RBSMXP` `emp_i9_ovlp` | **`95.55 ms` (`0.9435`, `~8.78 GB/s`)** | **`94.58 ms` (`0.9315`, `~8.87 GB/s`)** |

## 4. Overlap Comparison & Frozen Selection Rule

1. **Direct overlap measurement:** Per build on `y_i = ln(wall_arm / wall_arm00_BASE)` across the `n = 12` global interleaved rounds (`df = 11`, `t_0.975,11 = 2.201`), compute:
   - `sum_pos_main = sum(max(0, -mean_r(effect_f(r))))`
   - `actual_combo_saving = -mean_r(ln(wall_arm15(r) / wall_arm00(r)))`
   - `measured_alpha = 1 - actual_combo_saving / sum_pos_main` (when `sum_pos_main > 0`)
   - Record `measured_alpha - 0.1641` and the sum of the 7 aliased 2FI effects vs `0.1641 * sum_pos_main`.
2. **Hard gates:** Exact output digest parity on all 7 registered files (`wikidata-x4`, `wikidata`, `text`, `runs`, `pattern`, `records`, `random`), zero fallback, malformed-input parity, `#3820` `asm_check.py` parity (`avx512_regs == 0`, `F` absent), and peak RSS ratio `<= 1.10`.
3. **Selection rule for `S*` (incorporating `#3822` 1.5% secondary-loss envelope):**
   - Admit factor `f` into `S*` iff its main effect (or combined effect with a significant interaction such as `B+P` `H33`) improves Wikidata ×4 10T (or improves Wikidata ×1 1T without regressing ×4 10T) in **both builds**, OR improves beyond its 95% CI (`hi < 1.0`) in one build without regressing beyond its 95% CI (`lo > 1.0`) in the other.
   - Check every breadth guardrail corpus (`text`, `runs`, `pattern`, `records`, `random`) at 1T and 10T for the best measured arm matching `S*` (or nearest measured arm if `S*` is an unmeasured corner of `2^6`): no guardrail regression beyond **`1.5%` (`1.015x`)** secondary-loss envelope (delegated when Wikidata gains beyond noise and no Wikidata cell regresses).
4. **Final paired confirmation:** Before proposing `S*` as any production default, confirm `S*` in a dedicated paired i9 run against `arm00_BASE` (`worker-kernel-stack`) with Comet Lake `perf stat` counters.
