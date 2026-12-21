# Post-#3772 Inventory & Forecast Calibration Record (20 December 2026)

Machine-readable table: [`results/calibration-record-2026-12-20.tsv`](results/calibration-record-2026-12-20.tsv).

Parent baseline: **`worker-kernel-stack` (`#3772`, `a65ee40f2`)** — Wikidata ×4 (`838,800,784 B`, 10T unpinned) `101.13 ms` default / `102.13 ms` jcc32 (`#3800` paired control: `102.4245 ms` D / `102.782 ms` J).

## 1. Key Calibration Finding: New vs Recombined Operations

Today's forecasts separate cleanly into two regimes:

- **Recombined operations** (re-porting or stacking already-measured loops with `plan.py`'s overlap correction `COMPOSITION_OVERLAP_ALPHA = 0.1641`) stayed within **~0.01–1.3 percentage points** of physical measurements:
  - `#3772` `worker-kernel-stack`: forecast `101.57 ms` (overlap-adjusted) vs `101.13 ms` i9 (`-0.44 ms` error).
  - `#3786` `A1 retained-ranks` (on `split-flatq`): forecast `0.9629 D / 0.9687 J` vs `0.9629 D / 0.9556 J` i9 (`-0.005 pp` D, `-1.31 pp` J).
  - `#3812` `retained-ranks` (Candidate B on `worker-kernel-stack`): forecast `98.552 D / 98.646 J` (`99.187 / 99.325` conservative) vs `#3822` i9 readback (`jcc32` `100.43` vs `104.21 ms`, `0.9607 [0.949, 0.973]`; `default` x1 1T `0.9787`, x4 10T `1.0097 [0.963, 1.058]`) and `#3824` 40-round default rerun (`PASS`: `103.2113 -> 101.6077 ms`, **`0.97594 [0.96176, 0.99032]`**, `instr 0.94795`, `cycles 0.97616`).
  - `#3823` `P33` prior (`100.055 ms` D / `100.181 ms` J) vs post-timing projection (`100.027 D / 101.408 J`, `-0.028 ms` D / `+1.227 ms` J).
- **New operations** (paper-only forecasts of novel representations, fused stages, or microarchitectural claims) ran **30–150%+ optimistic** — often flipping sign:
  - `#3800` `split-flatq`: forecast `-5.34 ms` vs `-0.894 ms` D / `-1.868 ms` J (`16.7%` / `35.0%` of forecast; L2 residency absent, `runs` 10T `+14.59%`).
  - `#3791` `W1` width queues: paper `-0.771 ms`, VM `0.894x` D / `0.819x` J vs i9 `1.0029x` D / `1.0000x` J (STOP).
  - `#3794` `R1` clean-word certs: kernel forecast `0.9727x` vs VM `1.2584x` D / `1.2147x` J (STOP).
  - `#3815` `L05-R` / `L07-R` / `L14-R`: paper `-6.83%` / `-2.26%` / `-4.10%` vs VM real-data kernels `3.462x` / `1.604x` / `1.249x` D (STOP).
  - `#3817` `B3-fuse` (`mtf-fold`): R3 pre-reg `-8.57%..-4.49%` vs VM `1.1860x` (`+4.31%` wall, STOP).
  - `#3818` `rank/lanes` (`F1–F3`): forecast `+6.19 / +7.85 ms` vs VM `1.300–1.419x` (STOP).
  - `#3813` `Bridge A/I` + `M1–M4`: paper `0.80–0.90x` vs VM `1.113–2.841x` (`M3` VM trap `0.879x` inverted on i9 L1d `167%` misses, STOP).
  - `#3821` `law-aware-mathematics`: `A1`/`A2`/`B1`/`B3`/`C2` pre-reg `0.76–0.88x` vs real-data kernels `1.040–2.166x` (STOP); only `C1_spell8_xmm` (`0.988x D / 0.996x J`) beat `1.0x` in both builds.
  - `#3814` `D5` fused seal+wire: R1 paper `-21%` vs single-thread kernel `-6.1% D / -4.5% J` (`29% / 21%` realized) vs **physical i9 full-decode regression `+1.75% D` (`1.0175 [0.9938, 1.0418]`) / `+2.09% J` (`1.0209 [0.9976, 1.0448]`)** (`cycles 1.0132 / 1.0178`, `LLC-load-misses 1.0391 / 1.0425`). Disjoint `endpoint.arena` bloated L2/LLC across 10 workers — textbook kernel-to-full-decode sign flip -> **dropped from factorial factors**.
  - **Notable new-op exceptions that passed both real-data kernels and physical i9** (all uniform contiguous SIMD removing real instructions or LLC pressure):
    - `I1b` (`atlas-magic-avx2`): R1 `0.45x` -> kernel `0.386x D / 0.396x J` -> **i9 `0.9858 [0.9638, 1.0083] D` / `0.9847 [0.9643, 1.0054] J`** (`instr 0.9742 / 0.9747`, `branches 0.9438 / 0.9440`, `LLC 1.1345 / 1.1567`).
    - `D1` (`atlas-elim-bm8`): R1 `0.895x` -> kernel `0.910x D / 0.920x J` -> **i9 (`D1+D9`) `0.9905 [0.9723, 1.0089] D` / `0.9820 [0.9660, 0.9983] J`** (`instr 0.9910 / 0.9892`, `branches 0.9557 / 0.9557`, `br-miss 0.9758 / 0.9690`).
    - `H2` (`atlas-settle-v6`, Step 3.1 kernel gate): kernel `0.9687x D (15/15)` / `0.9672x J (13/15)` -> **i9 `0.9833 [0.9698, 0.9970] D` / `0.9888 [0.9724, 1.0054] J`** (`LLC 0.9792 / 0.9876`).

## 2. Step 3.1 Kernel Gates for Paper-Only Candidates (`H2` and `D9`)

Script & archived disassembly: [`../composition-probes/factorial-stack-composition/kernel_gate/run_gates.py`](../composition-probes/factorial-stack-composition/kernel_gate/run_gates.py) (pinned CPU 0, Rust 1.99.1, `default` + `jcc32`, exact parity before timing, `#3820` `objdump -d -C`). Raw results: [`../composition-probes/factorial-stack-composition/kernel_gate/results/kernel_gate_summary.json`](../composition-probes/factorial-stack-composition/kernel_gate/results/kernel_gate_summary.json).

| Candidate | Scope | `default` base -> cand (ratio, wins) | `jcc32` base -> cand (ratio, wins) | Parity / `#3820` | Admission |
|---|---|---:|---:|---|---|
| **`H2` (`atlas-settle-v6`)** | All 22,385 real `spell_settle` chunks (233 Open Wikidata blks, `209,495,219 B`) | `42.3411 -> 41.0879 ms` (**`0.968691`**, 15/15) | `42.6656 -> 41.3893 ms` (**`0.967163`**, 13/15) | Exact CRC; 3,198/3,392 quartet prefixes reused (`11.66 MB` saved); AVX2+CLMUL verified | **ADMIT (`S`)** |
| **`D9` (`atlas-elim-v6c`)** | Classic Narrow construction (`retained-ranks` OFF, 233 Open blks) | `97.5853 -> 90.7018 ms` (**`0.920090`**, 14/15) | `89.2254 -> 84.2966 ms` (**`0.950971`**, 13/15) | 233/233 exact (`acc=9484769`); `#3820` verified | **EXCLUDED** (structurally 0 instructions whenever `R=1`) |

## 3. Equivalence, Subsumption & Physical Readback Notes

- **`capRank/tile` (`#3816`, `58dfb8f7e`)** is the e-graph algebraic twin of **`retained-ranks` (`#3812`, `90c711f87`)**. It is subsumed by `R` (`retained-ranks`) and does not receive a separate flag.
- **`#3821` (`law-aware-mathematics`)** merged as `a4625fcb9`; **`#3823` (`flat-pair-price`)** merged as `0d000a6a5`; **`#3814` (`atlas-hill-climb`)** merged as `561bcddf3`.
- **`#3826` (`seal-reference-census`, `b216addb3`)**: block-local dictionary code reuse census found only **1,139 / 106,866** long requests repeat a reference including suffix (all within 13 bands); misses 3% gate -> **STOP** (no flag).
- **`#3824` (`bench-retained-rank-stack-x4-default-i9`, `PASS`):** `default` build Wikidata x4 10T (40 paired rounds, pin `274223792c2c`): `103.2113 -> 101.6077 ms`, **`0.97594 [0.96176, 0.99032]`**, RSS `1.0011`, `instructions 0.94795`, `cycles 0.97616`, `L1d-miss 0.99130`, `L2-miss 0.99431`, `LLC-miss 0.98984` (mechanism confirmed).
- **`#3835` (`bench-atlas-stack-i9`, `HOLD`):** pin `61f817308192`, bundle `atlas-stack-i9/run-20261221T021321Z.tar.gz` (`origin/evidence` `ff21a06c1dba`). `pf_wk_d5` regressed `+1.75% D / +2.09% J` (`LLC +3.91% / +4.25%`) and is **dropped from factorial factors**; `pf_wk_h2` (`S`), `pf_wk_i1b` (`M`), and `pf_wk_d1d9` (`B+D9`) all won both builds. Bundled `pf_wk_atlas` (including `D5`) measured `0.9755 [0.9608, 0.9905] D` / `0.9998 [0.9635, 1.0374] J` with all 5 breadth guardrails `ok`.
- **`#3836` (`bench-spell-long-fresh-i9`, `NO TRANSFER`):** fresh-buffer `decode_parallel` 10T (`7adb4a0d8` source): Wikidata x4 `0.9933 [0.9809, 1.0059]`, distinct-block corpus (3,532 blks, 2.67 GB) `0.9967 [0.9904, 1.0030]`, x1 `0.9958 [0.9819, 1.0098]`. Confirms P6's gain stays specific to the recycled-buffer `par_fused` route (separate from our factorial).
- **`#3833` (`bounded-inversion`)**: theoretical sorting-cost/contraction bound (Lean 4 checked, 16 lemmas); no decoder or flag.
- **`#3838` (`bulk-operation-synthesis`)**: Pass 1 -> induction pilot; best candidate `fused_dom_compact` forecasts `-0.10% D / -0.25% J` vs `#3812` (below 3% gate); no flag.
- **`#3840` (`pass1-out-zero-audit`)**: `out.resize(n + INLINE, 0)` zeroes only `0.302% Ir` (`0.0016 B/B` steady-state marginal) in `10t_par_fused`; removal forecasts `-0.124%` wall; keep as-is, no flag.

## 4. Frozen 5-Factor Resolution-V Factorial (`2^(5-1)_V`, 16 Runs; `X` Dropped After Batch 0 Diagnosis)

Following the physical i9 readbacks of `#3824` (`PASS`), `#3814`/`#3835` (`D5` regressed `+1.75% D / +2.09% J`, dropped), and the exploratory partial Batch 0 diagnosis of `bench-factorial-stack-i9` (`#3847`, `effort_seconds = 3857.6 s`, `overran = true`, `896` exact samples — **diagnosis only, NOT an acceptance verdict**; `frontier/deltas/2026-12-21-factorial-stack-batch0-diagnosis.md`), `X` (`spell-xmm8`) lost clearly in both builds (`+3.20% D / +3.47% J` on Wikidata ×4 10T, `+4.47% D / +4.00% J` on ×1 1T, `+3.76% D / +3.85% J` on ×4 1T) and is **dropped**. Both `F` (`atlas-fused-seal-wire`) and `X` (`spell-xmm8`) are held OFF in all 16 arms (Cargo features preserved for compatibility).

| Factor | Cargo Feature | Source | Loop / Stage | Evidence Level | Same-Loop Merge / Interaction |
|---|---|---|---|---|---|
| **`R`** | `retained-ranks` | `#3812` (`90c711f87`) | Pass 1 + `elim_construct` | i9 KEEP (`#3822` + `#3824`; b0 `-2.76% D / -2.06% J`) | Unaliased 2FIs with `B, S, M, P` |
| **`B`** | `atlas-elim-bm8` | `#3814` (`d0593bd3e`) | `elimination` | i9 win (`D1+D9`: `0.9905 D / 0.9820 J`) | Merged with `P` as `H33` (`eliminate_narrow_pair33_bm8_avx2`) |
| **`S`** | `atlas-settle-v6` | `#3814` (`d0593bd3e`) + Step 3.1 | `spell_settle` (CRC/RLE1) | i9 win (`0.9833 D / 0.9888 J`) | Unaliased 2FI with `M` (LLC) and `R/B/P` |
| **`M`** | `atlas-magic-avx2` | `#3814` (`d0593bd3e`) | `magic_scan` | i9 win (`0.9858 D / 0.9847 J`; b0 1T `-2.68% D / -1.91% J`) | Helps all 6 corpora; LLC `+13-16%` |
| **`P`** | `elim-pair33` | `#3823` (`0d000a6a5`) | `elimination` + `assign_bottom` | Kernel near-tie as `H33` (`0.9985x D`) | `P33` (`B=0`) vs merged `H33` (`B=1`); unaliased `BP` 2FI |

Defining relation & generator equations (Yates order `idx = R + 2B + 4S + 8M`, `arm00_BASE` all-OFF, `arm15_RBSM` all 4 i9-confirmed wins):
- Defining relation: **`I = -R·B·S·M·P`** (Resolution **V**: all 5 main effects AND all 10 two-factor interactions `RB, RS, RM, RP, BS, BM, BP [H33], SM, SP, MP` are mutually orthogonal and completely unaliased!)
- Base columns: `1 = R`, `2 = B`, `3 = S`, `4 = M`
- Generator: `5 = P = R ^ B ^ S ^ M`
- Overhead-fixed recipe (16 global interleaved rounds, `4 batches × 4 rounds`, `batch_seconds: 1800`) & predictions: [`../composition-probes/factorial-stack-composition/v5/README.md`](../composition-probes/factorial-stack-composition/v5/README.md) (`bench/cooperative/bench-factorial-v5-i9.json`).

## 5. Physical Readback (`bench-factorial-v5-i9`, `exit 0`, 35.8 min)

Attempt `bench-factorial-v5-i9/20261221T093449Z-1b0559ded49b` (`origin/evidence` `9660fcf1529ebd408817a154158f1d6617020191`, SHA-256 `58a9c9570bed7d68d3668c000e614971c43ab3abc6b6e6fe3e586d15183d2a42`, pin `1b0559ded49b8db768ea1b15fd95e8f22ece7794`, PR `#3852`). Full record: [`../../frontier/deltas/2026-12-21-factorial-v5-readback.md`](../../frontier/deltas/2026-12-21-factorial-v5-readback.md).

- **Batch durations (overhead fix confirmed, 0 overruns):** `17.1 m`, `5.5 m`, `5.5 m`, `5.4 m` (`35.8 min` total).
- **Selected `S* = {R, B, S, M}` = `arm15_RBSM`** (`P` / `H33` excluded: `10T` `main_P + BP = -0.04% D / +0.81% J`):
  - `default`: Wikidata ×4 10T **`102.97 -> 98.64 ms` (`8.50 GB/s`), `0.9592 [0.9421, 0.9766]` (`-4.08%`)** vs `emp_i9_ovlp` forecast `95.70 ms` (`0.9450`); ×1 1T **`0.9379 [0.9332, 0.9425]` (`-6.21%`)**.
  - `jcc32`: Wikidata ×4 10T **`102.88 -> 98.73 ms` (`8.50 GB/s`), `0.9542 [0.9270, 0.9822]` (`-4.58%`)** vs `emp_i9_ovlp` forecast `94.64 ms` (`0.9320`); ×1 1T **`0.9411 [0.9233, 0.9592]` (`-5.89%`)**.
- **Direct overlap measurement vs `plan.py` (`COMPOSITION_OVERLAP_ALPHA = 0.1641`):**
  - `default`: `sum_pos_rbsm_log = 0.04333`, `actual_combo_saving_log = 0.04168`, `measured_rbsm_2fi_sum_log = -0.00716`, **`measured_alpha = 0.0380`** (`diff = -0.1261`). Significant **`SM` synergy** (`-1.24% [-2.09%, -0.38%]`): `S`'s LLC relief offsets `M`'s LLC increase.
  - `jcc32`: `sum_pos_rbsm_log = 0.03973`, `actual_combo_saving_log = 0.04684`, `measured_rbsm_2fi_sum_log = +0.00796`, **`measured_alpha = -0.1789`** (`diff = -0.3430`, mildly super-additive).
- **Verdict:** **`HOLD (guardrail > 1.5%)`** solely on noisy `default/runs:10T` (`1.0255 [0.9934, 1.0586]`) and `default/pattern:10T` (`1.0226 [0.9989, 1.0469]`); `jcc32` is `< 1.00` on both. Next: frozen paired confirmation `bench-factorial-sstar-confirm-i9` (`arm15_RBSM` vs `arm00_BASE`, exact registered cells/reps, Comet Lake `perf stat`).

## 6. Frozen `S*` Paired Confirmation (`bench-factorial-sstar-confirm-i9`, `exit 0`, 7m 50s)

Attempt `bench-factorial-sstar-confirm-i9/20261221T115743Z-626b89497a9d` (`origin/evidence` `c648034a181682e9c1e6f428f68624d301d1a727`, SHA-256 `8bc200ac0a12e3fc444d81cf197812a645bb3e95dfcbe3a3ed3ecccb00fdaedb`, pin `626b89497a9ddd0ba483cbdf2667c746affa39ec`, PR `#3857`). Full record: [`../../frontier/deltas/2026-12-21-factorial-sstar-confirm-readback.md`](../../frontier/deltas/2026-12-21-factorial-sstar-confirm-readback.md).

- **Primary gain & mechanism CONFIRMED in both builds (`100.0%` enabled unmultiplexed Comet Lake `perf stat`):**
  - `default`: Wikidata ×4 10T **`103.06 -> 99.13 ms`, `0.9542 [0.9225, 0.9870]`** (`-4.58%`), ×1 1T **`0.9533 [0.9391, 0.9677]`**; `instructions 0.9188`, `cycles 0.9665`, `branch-misses 0.9703`, `L1d-miss 0.9758`, `l2_miss 1.0184`, `LLC 1.3266`.
  - `jcc32`: Wikidata ×4 10T **`103.64 -> 99.59 ms`, `0.9627 [0.9434, 0.9823]`** (`-3.73%`), ×1 1T **`0.9440 [0.9351, 0.9531]`**; `instructions 0.9139`, `cycles 0.9543`, `branch-misses 0.9592`, `L1d-miss 0.9757`, `l2_miss 0.9590`, `LLC 1.2696`.
- **Frozen verdict: `HOLD` (strictly tied to this confirmation alone)** on ONE noisy cell: `default:runs_10t` `1.01555 [0.98656, 1.04539]` (`hw = 0.0294`, `0.00055` over `1.015`). `default:pattern_10t` is `1.00011 [0.97995, 1.02068]` (`hw = 0.0204`), `jcc32:runs_10t` `1.00924 [0.99309, 1.02565]`, `jcc32:pattern_10t` `1.01286 [0.99615, 1.02986]`. All 8 remaining cells are `<= 1.00` in both builds. Next: separate guardrail follow-up `bench-factorial-sstar-guardrail-followup-i9`.

## 7. High-Precision Guardrail Follow-Up (`bench-factorial-sstar-guardrail-followup-i9`, `exit 0`, 2m 45s)

Attempt `bench-factorial-sstar-guardrail-followup-i9/20261221T132435Z-b83e00db8c09` (`origin/evidence` `5a251ddfbf3c8f7f546195da1253b36be1820e55`, SHA-256 `52f6330416f41ac641f6a0dd890036aeab5a35f1adbb9594363ce8093ea1de9a`, pin `b83e00db8c0937c793e8818ab1a417b0d9ac9e53`, PR `#3859`). Full record: [`../../frontier/deltas/2026-12-21-factorial-sstar-guardrail-followup-readback.md`](../../frontier/deltas/2026-12-21-factorial-sstar-guardrail-followup-readback.md).

- **Verdict: `RESOLVED_PASS`** (frozen confirmation `HOLD` stays untouched per owner amendment; `36/36` exactness + malformed `OK`, `4/4` `#3820` `asm_check.py` `OK`, `28/28` Comet Lake counters `100.0%` enabled):
  - `runs_10t` (`file_mult=8, inner_reps=32, ROUNDS=30`): **`default 0.98933 [0.97955, 0.99921]`** (`instr 0.9811`, `br-miss 0.9512`, `LLC 0.6912`), **`jcc32 0.98991 [0.98215, 0.99773]`** (`instr 0.9828`, `br-miss 0.9807`, `LLC 0.7799`) — **faster beyond 95% CI in both builds**.
  - `pattern_10t` (`file_mult=8, inner_reps=4, ROUNDS=30`): **`default 0.99721 [0.98987, 1.00460]`** (`instr 0.9884`, `br-miss 0.9754`), **`jcc32 0.99979 [0.98718, 1.01256]`** (`instr 1.0192`, `br-miss 1.0097`) — both strictly below `1.015`.
- **Recommendation (`needs_louis`):** ACCEPT & PROMOTE `S* = arm15_RBSM` (`retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2`; `P`/`F`/`X` excluded) as default on `worker-kernel-stack`.
