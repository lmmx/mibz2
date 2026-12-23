claim: decoder-composition--factorial-stack-composition
by: factorial-stack-composition
outcome: done
evidence: bench-factorial-v5-i9/20261221T093449Z-1b0559ded49b-batch-0003.tar.gz at 9660fcf1529ebd408817a154158f1d6617020191, SHA-256 58a9c9570bed7d68d3668c000e614971c43ab3abc6b6e6fe3e586d15183d2a42, attempt bench-factorial-v5-i9/20261221T093449Z-1b0559ded49b, pin 1b0559ded49b8db768ea1b15fd95e8f22ece7794 (#3852)

**Complete Resolution-V (`2^(5-1)_V`, `I = -R·B·S·M·P`) physical i9 readback (`exit 0`, `completeness: final`, `COMPLETE registered grid`, `n = 16`, `df = 15`).** Zero hard-gate failures across 32 interleaved arms and 12 cells.

## 1. Execution & Overhead Fix Confirmation
Wall span `09:34:49Z -> 10:10:37Z` (**35.8 min**, `overran = false` on all 4 batches vs `batch_seconds = 1800` / `expect = 45m`, confirming the 97.1% Batch-0 overhead fix): `batch-0000` `1,027.5 s` (`17.1 m`, `99c5e706f7eb`), `batch-0001` `332.6 s` (`5.5 m`, `96b788582f83`), `batch-0002` `332.2 s` (`5.5 m`, `986338a30012`), `batch-0003` `326.5 s` (`5.4 m`, `9660fcf1529e`).

## 2. Unaliased Main Effects & 2FIs (`n = 16`, `df = 15`)
- **Mains (WD ×4 10T; ×1 1T in parens):**
  - `R` (`retained-ranks`, **INCLUDE**): `default -2.44% [-3.12%, -1.75%]` (`-3.03%`), `jcc32 -1.63% [-2.51%, -0.73%]` (`-3.01%`).
  - `B` (`atlas-elim-bm8`, **INCLUDE**): `default -0.86% [-1.77%, +0.07%]` (`-0.60%`), `jcc32 -1.36% [-2.33%, -0.39%]` (`-0.97%`).
  - `S` (`atlas-settle-v6`, **INCLUDE**): `default -0.59% [-1.28%, +0.10%]` (`-0.84%`), `jcc32 -0.74% [-1.55%, +0.09%]` (`-0.39%`).
  - `M` (`atlas-magic-avx2`, **INCLUDE**): `default -0.41% [-1.30%, +0.49%]` (`-1.84%`), `jcc32 -0.22% [-0.94%, +0.50%]` (`-2.07%`).
  - `P` (`elim-pair33`, **EXCLUDE**): `default +0.29% [-0.26%, +0.83%]` (`+1.01%`), `jcc32 +0.83% [-0.16%, +1.83%]` (`+1.46%`).
- **2FIs (WD ×4 10T, `default` / `jcc32`):** `RB +0.52% / +0.47%`, `RS +0.05% / -0.32%`, `RM -0.20% / +0.56%`, `RP +0.17% / +0.58%`, `BS +0.68% / -0.01%`, `BM -0.52% / +0.26%`, `BP (H33) -0.32% [-1.26%, +0.62%] / -0.02% [-0.82%, +0.79%]` (1T `-0.36% / -0.46%`; 10T `main_P + BP` `-0.04% D / +0.81% J` -> `P` excluded), **`SM -1.24% [-2.09%, -0.38%] / -0.15% [-0.92%, +0.63%]`** (significant `default` synergy: `S` LLC relief offsets `M` LLC increase), `SP -0.15% / +0.43%`, `MP +0.14% / -0.28%`.

## 3. Overlap vs `plan.py` (`COMPOSITION_OVERLAP_ALPHA = 0.1641`)
On `arm15_RBSM` vs `arm00_BASE` (WD ×4 10T): `default` `sum_pos_rbsm_log = 0.04333`, `actual_combo_saving_log = 0.04168`, `expected_penalty_log = 0.00711`, `measured_rbsm_2fi_sum_log = -0.00716`, **`measured_alpha = 0.0380` (`diff = -0.1261`)**; `jcc32` `sum_pos_rbsm_log = 0.03973`, `actual_combo_saving_log = 0.04684`, `expected_penalty_log = 0.00652`, `measured_rbsm_2fi_sum_log = +0.00796`, **`measured_alpha = -0.1789` (`diff = -0.3430`, mildly super-additive)**.

## 4. Selected `S* = arm15_RBSM` vs `arm00_BASE` (All 12 Cells)
Features: `par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2`.
- **`default`:** `wikidata:10T` **`102.97 -> 98.64 ms` (`8.50 GB/s`), `0.9592 [0.9421, 0.9766]`** (RSS `1.0117`), `wikidata:1T` **`211.71 -> 197.86 ms` (`1.06 GB/s`), `0.9379 [0.9332, 0.9425]`** (RSS `1.0000`); `text:1T` `0.9741 [0.9683, 0.9799]`, `text:10T` `0.9920 [0.9731, 1.0113]`, `runs:1T` `1.0012 [0.9848, 1.0179]`, **`runs:10T` `2.00 -> 2.03 ms`, `1.0255 [0.9934, 1.0586]` *(HOLD)***, `pattern:1T` `0.9957 [0.9628, 1.0297]`, **`pattern:10T` `25.50 -> 26.28 ms`, `1.0226 [0.9989, 1.0469]` *(HOLD)***, `records:1T` `0.9751 [0.9705, 0.9798]`, `records:10T` `1.0035 [0.9895, 1.0177]`, `random:1T` `0.9842 [0.9786, 0.9899]`, `random:10T` `0.9893 [0.9772, 1.0016]`.
- **`jcc32`:** `wikidata:10T` **`102.88 -> 98.73 ms` (`8.50 GB/s`), `0.9542 [0.9270, 0.9822]`** (RSS `1.0072`), `wikidata:1T` **`212.01 -> 199.55 ms` (`1.05 GB/s`), `0.9411 [0.9233, 0.9592]`** (RSS `1.0000`); `text:1T` `0.9812 [0.9726, 0.9899]`, `text:10T` `0.9922 [0.9684, 1.0165]`, `runs:1T` `0.9916 [0.9655, 1.0184]`, `runs:10T` `2.01 -> 1.99 ms`, `0.9960 [0.9707, 1.0221]`, `pattern:1T` `1.0123 [0.9869, 1.0384]`, `pattern:10T` `26.84 -> 26.01 ms`, `0.9776 [0.9495, 1.0066]`, `records:1T` `0.9658 [0.9567, 0.9749]`, `records:10T` `0.9899 [0.9735, 1.0066]`, `random:1T` `0.9747 [0.9646, 0.9850]`, `random:10T` `0.9878 [0.9700, 1.0058]`.

**Verdict: `HOLD (guardrail > 1.5%)`.** Both flagged cells are noisy `default`-only estimates straddling `1.00` (`jcc32` is `< 1.00` on both).

## 5. Next Action
Queue and run the frozen paired `S*` confirmation `bench-factorial-sstar-confirm-i9` (`research/composition-probes/factorial-stack-composition/confirm/`) comparing `arm15_RBSM` vs `arm00_BASE` in both builds with Comet Lake unmultiplexed `perf stat`, **exact as registered without changing repetitions or adding cells**. Keep `HOLD` tied strictly to that frozen confirmation alone; if `default/runs_10t` or `default/pattern_10t` still cannot resolve a 1.5% effect from that run, register a separate guardrail follow-up (longer samples, own decision rule, instruction & branch-miss alignment check) before measuring it.
