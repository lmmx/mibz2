# Resolution-V Factorial Design & Pre-Registration (`bench-factorial-v5-i9`)

Frozen before data collection, 21 December 2026. Supersedes `bench-factorial-stack-i9` (`#3847`), whose Batch 0 overran its 1,800 s allowance (`3,857.6 s`, 896 exact samples; diagnosis recorded in [`frontier/deltas/2026-12-21-factorial-stack-batch0-diagnosis.md`](../../../../frontier/deltas/2026-12-21-factorial-stack-batch0-diagnosis.md)). Plan: [`bench/cooperative/bench-factorial-v5-i9.json`](../../../../bench/cooperative/bench-factorial-v5-i9.json).

## 1. Batch-0 Overhead Root Cause & Fixes

Only `111.1 s` of Batch 0's `3,857.6 s` were inside the decode timers (97.1% overhead):
1. **Quiet-machine gate misfire (~2,688 s / ~70%):** `examples/ab.rs:4120-4130` subtracts the child's reported `cpu` from total system busy jiffies over the full child lifetime; `i9/clock.rs` reported `cpu = cpu_seconds() - c0` (excluding the warm+verify pass and shell work), so `unseen_s / span > 0.50` triggered a 2.0 s `GATE_SAMPLE_S` sleep on every invocation (`1,344 × 2.0 s`). **Fix:** `v5/clock.rs` reports full process `RUSAGE_SELF` as `"cpu"` (matching `examples/ab.rs` `child`), plus `"timed_cpu"` for decode-only CPU.
2. **Per-sample `i9/child.sh` startup (~430–500 s / ~12%):** Every `child` call ran `rustc -vV`, `sha256sum` on 47.4 MB `wikidata-x4.bz2`, `git rev-parse × 2`, `ab cores-list 1`, and `getconf`. **Fix:** `v5/child.sh` resolves/builds/checks `#3820` once during `validate`, writes `target/factorial-v5-ready/<arm>.env`, and its `child` fast path spawns **zero subprocesses** before `exec`.
3. **Redundant `wikidata-x4` 1T cell (~163 s) + SipHash (~43 s):** **Fix:** `v5/clock.rs` uses the fast 4-lane multiply-rotate 64-bit `Hash` from `examples/ab.rs`, and runs `corpora/wikidata.bz2` with `reps=4` at 10T (`838,800,784 B`) and `reps=1` at 1T (`209,700,196 B`), verifying each full digest independently before emitting the canonical 1× hash for `verify_grid`.
4. **One-time Batch-0 builds + `asm_check.py` (~320–350 s / ~8%):** Shared Cargo target dir per build profile (`default` / `jcc32`).

## 2. Factors (`F` and `X` Dropped)

Base features held ON in every arm: `par-fused,worker-kernel-stack` (`#3772`).

- **Dropped `F` (`atlas-fused-seal-wire`):** regressed `+1.75% D / +2.09% J` on physical i9 (`bench-atlas-stack-i9`).
- **Dropped `X` (`spell-xmm8`):** exploratory partial Batch-0 loss in both builds (`+3.20% D / +3.47% J` on Wikidata ×4 10T, `+4.47% D / +4.00% J` on ×1 1T, `+3.76% D / +3.85% J` on ×4 1T).

| Factor | Cargo Feature | Source | Stage / Same-Loop Merge | Evidence |
|---|---|---|---|---|
| **`R`** | `retained-ranks` | `#3812` / `#3824` | Pass 1 + `elim_construct` | i9 PASS (`default 0.97594`, `jcc32 0.9607`; b0 `-2.76% D / -2.06% J`) |
| **`B`** | `atlas-elim-bm8` | `#3814` / `#3835` | `elimination` (merges with `P` as `H33`) | i9 win (`D1+D9`: `0.9905 D / 0.9820 J`) |
| **`S`** | `atlas-settle-v6` | `#3814` / `#3835` | `spell_settle` (`CRC/RLE1`) | i9 win (`0.9833 D / 0.9888 J`) |
| **`M`** | `atlas-magic-avx2` | `#3814` / `#3835` | `magic_scan` | i9 win (`0.9858 D / 0.9847 J`) |
| **`P`** | `elim-pair33` | `#3823` | `elimination` (`P33` if `B=0`, `H33` if `B=1`) | Kernel near-tie as `H33` (`0.9985x D`) |

## 3. Frozen `2^(5-1)_V` Design (16 Arms × 2 Builds = 32 Interleaved Arms)

- **Defining relation:** **`I = -R·B·S·M·P`** (Resolution **V**: all 5 main effects AND all 10 two-factor interactions `RB, RS, RM, RP, BS, BM, BP [H33], SM, SP, MP` are mutually orthogonal and completely unaliased!).
- **Base columns** (Yates order `idx = R + 2B + 4S + 8M`): `1 = R`, `2 = B`, `3 = S`, `4 = M`.
- **Generator:** `5 = P = R ^ B ^ S ^ M` (`arm00_BASE` is all-OFF; `arm15_RBSM` is all 4 i9-confirmed wins without `P`).

| idx | Arm | R | B | S | M | P | Features (beyond `par-fused,worker-kernel-stack`) |
|--:|---|:-:|:-:|:-:|:-:|:-:|---|
| 0 | `arm00_BASE` | 0 | 0 | 0 | 0 | 0 | *(none)* |
| 1 | `arm01_RP` | 1 | 0 | 0 | 0 | 1 | `retained-ranks,elim-pair33` |
| 2 | `arm02_BP` | 0 | 1 | 0 | 0 | 1 | `atlas-elim-bm8,elim-pair33` (`H33`) |
| 3 | `arm03_RB` | 1 | 1 | 0 | 0 | 0 | `retained-ranks,atlas-elim-bm8` |
| 4 | `arm04_SP` | 0 | 0 | 1 | 0 | 1 | `atlas-settle-v6,elim-pair33` |
| 5 | `arm05_RS` | 1 | 0 | 1 | 0 | 0 | `retained-ranks,atlas-settle-v6` |
| 6 | `arm06_BS` | 0 | 1 | 1 | 0 | 0 | `atlas-elim-bm8,atlas-settle-v6` |
| 7 | `arm07_RBSP` | 1 | 1 | 1 | 0 | 1 | `retained-ranks,atlas-elim-bm8,atlas-settle-v6,elim-pair33` (`H33`) |
| 8 | `arm08_MP` | 0 | 0 | 0 | 1 | 1 | `atlas-magic-avx2,elim-pair33` |
| 9 | `arm09_RM` | 1 | 0 | 0 | 1 | 0 | `retained-ranks,atlas-magic-avx2` |
| 10 | `arm10_BM` | 0 | 1 | 0 | 1 | 0 | `atlas-elim-bm8,atlas-magic-avx2` |
| 11 | `arm11_RBMP` | 1 | 1 | 0 | 1 | 1 | `retained-ranks,atlas-elim-bm8,atlas-magic-avx2,elim-pair33` (`H33`) |
| 12 | `arm12_SM` | 0 | 0 | 1 | 1 | 0 | `atlas-settle-v6,atlas-magic-avx2` |
| 13 | `arm13_RSMP` | 1 | 0 | 1 | 1 | 1 | `retained-ranks,atlas-settle-v6,atlas-magic-avx2,elim-pair33` |
| 14 | `arm14_BSMP` | 0 | 1 | 1 | 1 | 1 | `atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2,elim-pair33` (`H33`) |
| 15 | `arm15_RBSM` | 1 | 1 | 1 | 1 | 0 | `retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2` |

## 4. Power Analysis, Predictions & Selection Rule

- **Power (from Batch 0 `rep_sd`: `1.39% D / 0.90% J`):** At **16 global interleaved rounds** (`4 batches × 4 rounds`, `df = 15`, `t_0.975,15 = 2.1314`), the 95% CI half-width is **`±0.37% D / ±0.24% J`** for every main effect and every 2FI (and `±1.05% D / ±0.68% J` for single arm-vs-BASE contrasts), cleanly resolving ~1% effects.
- **Predictions (`COMPOSITION_OVERLAP_ALPHA = 0.1641`, Wikidata ×4 10T):**
  - `default` (`plan_base=105.223 ms`, `i9_base=101.27 ms`): mains (`plan_ovlp / emp_i9_ovlp`) `R -3.92% / -2.02%`, `B -0.70% / -0.88%`, `S -0.13% / -1.40%`, `M -1.21% / -1.19%`, `P +0.01% / 0.00%`; `arm15_RBSM`: `emp_i9_ovlp ~95.70 ms (0.9450, ~8.76 GB/s)`.
  - `jcc32` (`plan_base=106.143 ms`, `i9_base=101.54 ms`): mains (`plan_ovlp / emp_i9_ovlp`) `R -4.18% / -3.29%`, `B -0.59% / -1.48%`, `S -0.14% / -0.94%`, `M -1.25% / -1.28%`, `P +0.08% / +0.19%`; `arm15_RBSM`: `emp_i9_ovlp ~94.64 ms (0.9320, ~8.87 GB/s)`.
- **Overlap comparison:** On `arm15_RBSM` (`R+B+S+M`), compare `measured_alpha = 1 - (-ln(wall_arm15 / wall_arm00)) / sum_pos_main` against `0.1641` and compare the sum of the 6 unaliased 2FIs among `{R, B, S, M}` against `0.1641 * sum_pos_main`.
- **Selection rule for `S*`:** Admit factor `f` iff it improves Wikidata ×4 10T (or ×1 1T without regressing ×4 10T) in both builds, or gains beyond its 95% CI in one build without regressing beyond its 95% CI in the other. Admit `P` with `B` (`H33`) if the unaliased `BP` interaction makes `(main_P + BP) < 0` in both builds. Hard gates: exact digests, zero fallback, `#3820` asm parity, RSS `<= 1.10x`, and breadth guardrails within `#3822`'s **1.5% (`1.015x`)** secondary-loss envelope. Confirm `S*` in a final paired i9 run against `arm00_BASE` with Comet Lake `perf stat` before proposing defaults.
