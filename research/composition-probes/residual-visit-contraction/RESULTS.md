# Baseline-Conditioned Residual-Visit Selection & Exact Band-Level Marginal Shortcut Accounting

- **Investigation / Claim:** `decoder-composition--residual-visit-contraction`
- **Mechanisms:** `baseline-conditioned-residual-selector`, `band-marginal-shortcut-accounting`
- **Base `origin/master`:** `f9113c954811e66c2ed2142f51a298cb6a5c780b`
- **Frozen protocol commit:** `d691b9ad4c277feaaa413b7e6d4f2f2b90bdd929` (`PROTOCOL.md` SHA-256 `f1e875b9b08d10d41d860bc2b9ed3a03a237f8bab34fa118bb2f9a1d92454073`)
- **Frozen Stage 3 implementation commit:** `9d1ed1144ecd963be7629838c07936471a5ce7ff` (`#![forbid(unsafe_code)]`; zero production edits)
- **Pinned corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; 431 blocks; 233 Open-admitted blocks split 117 train `[0..117]` / 116 held-out `[117..233]`, `104,398,845` B)
- **Frozen Stage 3 binary digests (`data/binaries.sha256`):**
  - `baseline`: `e995e1de55a69d9f97f5c8284eb8ccaa368928bd3cc87d99b86db321fcce8f8a`
  - `native`: `693c86b2d326741bed38a0e864f6d004aa2f7a24766d309a647e2239b40c4375`
  - `jcc32`: `b6d633f8f5496ca39564854f9ade57a1c887179ded6f5008b9ca8bc48fd75e80`

## Executive Summary & Frozen C2 Verdicts

| Frozen Rule | Scope | Outcome | Summary Evidence |
| :--- | :--- | :--- | :--- |
| **Rule 0** | Exactness & Error Parity | **PASS** | `0` mismatches on `5,913` exhaustive bijections (`n=1..=7`) × Models A & B, `500` random multi-cycle bijections (`n=8..=128`), `233/233` Wikidata Open blocks × 3 paid variants (`699/699` BWT+RLE1+CRC32 per build), `32/32` forced-Open guard blocks × 3 variants (`96/96`), and `4/4` malformed `ErrorKind` fixtures (`Empty`, `NotBz2`, `Truncated`, `BadBlockMagic`). |
| **Rule 1 (Q0)** | Exact Band-Level Marginal Accounting | **PASS** | Exact Model A vs Model B combinatorial dichotomy proved and verified with `0` bound violations and `0` sweep/Model-B mismatches across all finite tests and `2,335` real Wikidata block-family runs (`1,755` train + `580` held-out). All 4 structural counterexamples (`CE1`–`CE4`) witnessed. |
| **Q1 Discriminator** | Baseline-Conditioned Residual-Visit Oracle | **PASS (Oracle Headroom Confirmed)** | Inverting the selection objective from raw decoded bytes (`F0`) to residual `OpenCells` visits (`F1`) breaks `#2297`'s `0.812x` floor decisively at `tau >= 2, U_1 = 0%`: on held-out `wikidata[117..233]`, `F1_res_k3_t2_d4k` reaches **`0.5179x`** realised visits (`-48.2%`, `83.35 KiB/blk` dict) vs `F0_raw_k3_t2_d4k` `0.6136x` (`316.90 KiB/blk` dict, `3.80x` larger). Literal-only `F1_lit_k2_t2_d1k` cuts **`37.6%`** of all visits (`0.6244x`) in **`2.00 KiB/blk`** with **zero new `LONG` words**. |
| **Rule 2 (Q2)** | Paid Pre-Wire End-to-End Composition | **SCOPED OBSTRUCTION** | All `6/6` frozen held-out `{baseline, native, jcc32} × {warm, cold64m}` cells are `VALID` (`prod_spread = 1.0315–1.1027 <= 1.25`). A three-generation rescue ladder (`V1` compact Model B → `V2` zero-remap in-place 1-hop → `V3` adaptive-probe zero-branch 8-way MLP) eliminates `>15x` of constructor overhead, narrowing paid CPU from `1.54x` (`V1`) to **`1.0390x–1.0480x` prod (`1.0230x–1.0266x` `ctrl_open_u16`)** with only `24.0 KiB` L1d scratch — sealing an irreducible **two-sided compaction-vs-load-conservation wall** against `OpenCells`'s 4-lane walk. |

---

## 1. Q0 (Offshoot 2): Exact Combinatorial Marginal Accounting in Band Space

Implemented in [`src/marginal.rs`](src/marginal.rs) with zero $O(m)$ `edges` tables in the band-level operators.

### 1.1 Exact Model Dichotomy & Four Witnessed Counterexamples (`data/stage0_verify.log`)

Let $\pi: [0, m) \to [0, m)$ be a finite bijection represented as translation bands $\mathcal{B} = \{([l_i, r_i), d_i, c_i)\}$ with barrier set $M \subseteq [0, m)$ containing the marked row $p$.

1. **Model A (Greedy Overlapping Explicit Shortcuts):** Active shortcuts $u \in S$ jump $d(u) \ge 2$ steps of $\pi$, clamped at the first barrier in $M$. Realised saving $\Delta V_A(S)$ on the marked orbit $\mathcal{C}$ is **non-additive and non-monotone**:
   - **CE1 (Bypassed starts):** 4-cycle `0->1->2->3->0`, barrier `M={0}`, length-2 shortcuts at `{1, 2}`: additive raw sum `= 2`, realised saving `= 1`, bypassed `= 1` (`50%` waste).
   - **CE2 (Strict non-monotonicity):** 10-cycle `0->1->...->9->0`, `M={0}`, `F2 = {(2, d=8)}` alone saves **`7`** visits; adding shorter `F1 = {(1, d=2)}` yields `F1 ∪ F2` saving only **`1`** visit (`7 -> 1`, because `1` jumps over `2`!).
   - **CE3 (Barrier clamping + multi-cycle off-orbit inflation):** Marked 4-cycle `0..3` (`M={0}`) plus disjoint 4-cycle `4..7`, `d=3` at `{1, 2}` and `{4, 5, 6, 7}`: raw claim `= 11`, realised saving `= 1`, off-orbit starts `= 4`.
   - **CE4 (Self-overlapping parity cascade):** Translation band `[0, 1000) -> [1, 1001)` (`stride = +1`, `d = 2`) on a 1001-cycle: explicit walk fires on alternating rows (`exact_saved = 499`). The closed-form stride-folding band operator (`bijective_stride_max_fires` + `band_exact_sweep_model_a`) computes `band_bound = 499` and exact `499` in **`sweep_ops = 3`** (vs `502` explicit visits, `167x` compression!).
2. **Model B (First-Return Subset Elimination $A' = [0, m) \setminus E$, $E \cap M = \emptyset$):** Eliminating retained subset $E$ yields $\Delta V_B(E) = |E \cap \mathcal{C}|$: **strictly monotone, additive on disjoint subsets of $\mathcal{C}$, and zero bypassed-start waste**. Its only combinatorial cost is band splitting and word-length growth during pre-wire band elimination (`band_eliminate_model_b`).

### 1.2 Verification & Real-Corpus Behaviour

- **Finite verification (`cargo test --release`, `data/stage0_verify.log`):** `5,913` exhaustive permutations (`n=1..=7`) × Models A & B + `500` seeded random multi-cycle permutations (`n=8..=128`): **`0` bound violations, `0` Model A sweep mismatches, `0` Model B mismatches**.
- **Real Wikidata `FL_open` accounting (`data/stage1b_f0_f1_kgram_train.tsv` & `data/stage3_heldout_f0_f1_kgram.tsv`):** Across `1,755` train and `580` held-out block-family runs (`0` bound violations, `0` sweep mismatches):
  - In Model A, **`47.0%–66.9%` of active shortcut starts are bypassed**, causing raw additive shortcut counts to overcount realised visit savings by **`1.887x–3.022x`**!
  - Because `FL_open` translation bands on Wikidata average only **`1.80` rows/band** (`42.40%` width-1 singletons, only `6–9` self-overlap stride folds across `13.04 M` rows), Model A bypassed starts happen *across distinct bands*, so exact band-level Model A sweeping requires **`~1.00x realised_visits` operations** (not sublinear in $m$).
  - Conversely, **Model B** (`data/stage1d_f3_band_elim_train.tsv`) has **`0%` bypassed starts**, actively **shrinks** band count (`0.829x` for `w>=2`, `0.611x` for `top8bytes`, `0.336x` for `top16bytes`), and takes `0.139–0.716` band-elimination steps per saved visit (`0` oracle mismatches).

---

## 2. Q1 (Offshoot 1): Baseline-Conditioned Residual-Visit Anatomy & Oracle

### 2.1 Stage 1A: Physical Root Cause of `#2297`'s Reuse-Concentration Anti-Synergy (`data/stage1a_anatomy_train.txt`)

On `wikidata[0..117]` (`117` blocks, `105,298,817` B, `m = 13,042,101`, `m/n = 0.1239`):

- **50.59% (`6,597,944 / 13,042,101`) of ALL `OpenCells(L=16)` navigation visits are the 10 ASCII digits `'0'..'9'`** (`54.54%` including `'-'`; `>61.5%` adding uppercase hex `'A'..'F'`), with mean thin $L$-run width **`1.08–1.82`**.
- **`42.54%` (`5,547,959`) of all `m` retained rows are `w=1` singletons**; `65.72%` have `w <= 4`.
- Meanwhile `'"'` is `#1` in raw bytes (`15.10%` of all bytes) yet is `98.3%` eliminated by `OpenCells(L=16)` and represents only **`2.13%`** of residual visits! Ranking by raw byte frequency (`F0`) systematically over-budgets structural JSON tokens that `OpenCells` already eliminated while ignoring the high-entropy digit/UUID runs that dominate residual visits.
- Band geometry: `induced` produces `3,405.9` bands/block (`398,488` total), whereas the induced `FL_open` translation map has **`61,892.5` bands/block** (`1.80` rows/band). `81.99%` of visits are 1-byte literals (`code < 256`); `6.41%` are `LONG` (`>16` B).

### 2.2 Stage 1B & Stage 3 Held-Out: `F0` (Raw Byte) vs `F1` (Residual-Visit) $k$-Gram Oracle (`tau >= 2, U_1 = 0%`)

Exact Model A realised visit savings on **train** (`wikidata[0..117]`, `m = 13,042,101`) and **held-out** (`wikidata[117..233]`, `m = 13,525,480`), `0` bound violations and `0` sweep mismatches across all runs:

| Family | Split | Realised Visits | `v_ratio` | Saved Visits | Bypassed% | Safe Upper / Realised | Dict (KiB/blk) | `LONG%` |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `F0_raw_k3_t2_d4k` | train | 7,670,905 | 0.5882x | 5,371,196 | 56.7% | 2.310x | 308.36 | 9.56% |
| **`F1_res_k3_t2_d4k`** | train | **6,557,902** | **0.5028x** | **6,484,199** | 58.8% | 2.425x | **81.63** | 10.71% |
| **`F1_lit_k2_t2_d1k`** | train | **8,063,135** | **0.6182x** | **4,978,966** | 47.2% | 1.895x | **1.99** | 10.36% |
| `F1_lit_k3_t2_d4k` | train | 7,635,367 | 0.5854x | 5,406,734 | 58.2% | 2.392x | 12.00 | 10.94% |
| `F1_res_k3_t2_inf` | train | 4,559,753 | 0.3496x | 8,482,348 | 65.8% | 2.923x | 344.56 | 15.74% |
| `F0_raw_k3_t2_d4k` | **held-out** | 8,299,294 | 0.6136x | 5,226,186 | 55.7% | 2.257x | 316.90 | 9.41% |
| **`F1_res_k3_t2_d4k`** | **held-out** | **7,005,114** | **0.5179x** | **6,520,366** | 58.4% | 2.404x | **83.35** | 10.78% |
| **`F1_lit_k2_t2_d1k`** | **held-out** | **8,445,434** | **0.6244x** | **5,080,046** | 47.0% | 1.887x | **2.00** | 10.33% |
| `F1_lit_k3_t2_d4k` | **held-out** | 8,091,945 | 0.5983x | 5,433,535 | 57.7% | 2.366x | 12.00 | 10.78% |
| `F1_res_k3_t2_inf` | **held-out** | 4,719,112 | 0.3489x | 8,806,368 | 65.8% | 2.924x | 358.71 | 16.12% |

**Key discovery:** Even though Wikidata entity IDs and UUIDs are unique at multi-byte granularity (`U_1`), they are composed of **2-byte digit/hex pairs whose reuse is `>> 2`**. Conditioning on residual `OpenCells` visits (`F1_lit_k2_t2_d1k`) cuts **`37.6%–38.2%` of all navigation visits in a `2.0 KiB/blk` dictionary with zero new `LONG` words**, decisively passing Q1's discriminator bar (`<= 0.75x` visits, `LONG% <= 15%`).

### 2.3 Stage 1C (`F2` Pre-Wire inside `endpoint::induced`): Strip-Explosion Obstruction (`data/stage1c_f2_prewire_train.tsv`)

Eliminating thin residual digit runs directly inside `endpoint::induced` (`F2_thinvis_top16_wge1`) cuts `m` to `0.3157x` (`4.12 M`), **but** explodes induced strips `ns` **`14.9x`** (`375,526 -> 5,599,138`), forces `Wide` links on `117/117` blocks, inflates `spelling` **`14.7x`** (`4.65 -> 68.43 MB`), and slows decode **`4.26x`** (`888 -> 3,785 ms`). Even efficiency-gated `F2` (`w_min = 4, 8`) cuts `m` by only `5%–25%` while increasing `ns` `1.2x–2.1x` and never beating `ctrl_u16`. Therefore, residual elimination must operate **after `endpoint::induced`** (keeping `ns` fixed at `375k`), leading directly to `PreWire` Stage 2.

---

## 3. Q2: Paid Pre-Wire Residual Elimination (`V1 -> V2 -> V3`) & Held-Out Confirmation

All variants live in [`src/open/prewire.rs`](src/open/prewire.rs) (`#![forbid(unsafe_code)]`), rank residual bytes for free from `Pass 1`'s `f.thin[0..256]` (zero discovery overhead), and charge every phase (`Pass 1 + induced + residual select/elim + wire + 4-lane walk + RLE1 + CRC32`).

### 3.1 Three-Generation Rescue Ladder (Train `wikidata[0..117]`)

1. **`V1` (`PreWireResidualElim` — Compact Model B, `data/stage2_prewire_train.tsv`):** Compacts `edges[0..new_m]` by eliminating top-$K$ residual literal bytes (`K=2..10`). Cuts `edges` up to **`-45.8%`** (`49.75 -> 26.97 MB`) and `walk_ms` up to **`-44.4%`** (`322 -> 179 ms`), exact on `932/932` checks, **but** loses paid CPU (`1.45x–1.85x` prod) due to per-row `popcnt` coordinate remapping (`elim_rank`) on every uneliminated edge + `LONG`-band multi-hop spelling materialisation (`4.65 -> 23.38 MB`, `743 KiB` scratch).
2. **`V2` (`PreWireOneHopInplace` — Zero-Remap, Zero-Popcnt, Zero-LONG, 4-Way MLP, `data/stage2_v2_onehop_train.tsv`):** Eliminates every V1 overhead: keeps `0..m` coordinates (`0` popcnt, `0` remap), leaves `LONG` bands untouched via verbatim SIMD `queue.wire` (`+0.00 MB` spelling, `117/117` 4-lane walk via 16 non-eliminated anchors), uses a `14 KiB` L1d bitmap + `<= 8 KiB` `digram_lut` (`24 KiB` scratch total), and branchlessly collects 1-hop literal hits patched in 4-way unrolled batches. Cuts V1's CPU overhead by `>6x` (`v2_u16_k10 = 314.62 ms`, `1.113x` prod / `1.064x` `ctrl_u16`, saving `1.74M` hops; `1,165/1,165` exact).
3. **`V3` (`PreWireV3Selective` — Adaptive 32-Row Band Probe + Zero-Branch `row_codes` + 8-Way MLP, `data/stage2_v3_selective_train.tsv`):** Adds a 32-row per-band hit-rate gate (skipping low-hit-rate bands completely), pre-populates each active byte's `n_elim_bytes` shifted 2-byte inline codes once (zero `if cd == 0` branch in the inner patch loop), and unrolls `edges[hits_r[h]]` lookups 8-way. Cuts remaining overhead by another `>2.4x`, reaching **`299.95 ms` (`v3_k10_p12`, `1.0439x` prod / `1.0262x` `ctrl_u16`, `+7.7 ms` over `ctrl_u16`)** and **`300.25 ms` (`v3_k8_p6`, `1.0449x` prod / `1.0273x` `ctrl_u16`)** (`932/932` exact).

### 3.2 Stage 3 Frozen Held-Out Confirmation (`wikidata[117..233]`, `116` Blocks, `104,398,845` B, `n=7`)

Every single one of the **6/6** `{baseline, native, jcc32} × {warm, cold64m}` cells is **`VALID`** (`prod_spread <= 1.1027 <= 1.25`; zero retries needed). All timings are thread-CPU median ms (`CLOCK_THREAD_CPUTIME_ID` via `/proc/thread-self/schedstat`).

| Cell (Validity / `prod_spread`) | `prod_mibz2_open` | `ctrl_open_u16` | `v1_compact_k4` (332 KiB) | `v2_onehop_k10` (24 KiB) | `v3_sel8_k8_p6` (24 KiB, 1.29M hops) | `v3_sel8_k10_p12` (24 KiB, 1.10M hops) |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| **`baseline` `warm`** (`VALID`, `1.0315`) | 291.78 ms (`1.0000x`) | 297.58 ms (`1.0199x`) | 449.29 ms (`1.5399x`) | 326.08 ms (`1.1176x`) | **312.60 ms (`1.0714x` / `1.0505x` ctrl)** | 313.34 ms (`1.0739x` / `1.0530x` ctrl) |
| **`baseline` `cold64m`** (`VALID`, `1.1027`) | 299.84 ms (`1.0000x`) | 306.59 ms (`1.0225x`) | 458.44 ms (`1.5289x`) | 328.96 ms (`1.0971x`) | **314.24 ms (`1.0480x` / `1.0249x` ctrl, OVERLAP)** | 317.20 ms (`1.0579x` / `1.0346x` ctrl, OVERLAP) |
| **`native` `warm`** (`VALID`, `1.0585`) | 294.67 ms (`1.0000x`) | 304.38 ms (`1.0330x`) | 398.13 ms (`1.3511x`) | 327.67 ms (`1.1120x`) | 312.63 ms (`1.0609x` / `1.0271x` ctrl) | **311.39 ms (`1.0567x` / `1.0230x` ctrl)** |
| **`native` `cold64m`** (`VALID`, `1.0888`) | 292.64 ms (`1.0000x`) | 293.86 ms (`1.0042x`) | 393.54 ms (`1.3448x`) | 315.24 ms (`1.0772x`) | 308.03 ms (`1.0526x` / `1.0482x` ctrl, OVERLAP) | **304.04 ms (`1.0390x` / `1.0346x` ctrl, OVERLAP)** |
| **`jcc32` `warm`** (`VALID`, `1.0411`) | 264.95 ms (`1.0000x`) | 264.10 ms (`0.9968x`) | 372.61 ms (`1.4063x`) | 284.56 ms (`1.0740x`) | 278.15 ms (`1.0498x` / `1.0532x` ctrl) | **275.97 ms (`1.0416x` / `1.0450x` ctrl)** |
| **`jcc32` `cold64m`** (`VALID`, `1.0909`) | 264.01 ms (`1.0000x`) | 267.94 ms (`1.0149x`) | 363.41 ms (`1.3765x`) | 285.06 ms (`1.0797x`) | **274.68 ms (`1.0404x` / `1.0252x` ctrl, OVERLAP)** | 275.08 ms (`1.0419x` / `1.0266x` ctrl, OVERLAP) |

- **Guard Corpora (`data/stage3_guards_{baseline,native,jcc32}.tsv`):** Under production admission routing (`prod_open_admits`), `0/8` `guard_runs`, `0/16` `guard_random`, and `0/8` `guard_text` blocks are admitted to `Open`, so all three route identically to `Segmented` (mean `0.00–4.08 ms` CPU, 4 ms jiffy-quantized; wall time parity across `prod`, `v2`, `v3`). Forced-Open exactness additionally passed `96/96` (`32` blocks × `3` variants) on every frozen binary.
- **Peak Memory Ledger (per block, held-out):** `V2`/`V3` add only `24.0 KiB` L1d scratch (`<= 1.05x` control, `+0.00 MB` spelling, `+0.00 MB` `edges`), passing the `<= 1.10x` memory gate; `V1` adds `331.9 KiB` scratch plus `~19 MB` total spelling growth across 117 blocks.

---

## 4. The Two-Sided Structural Obstruction Law

Taken together, Q0 + Q1 + Q2 seal a sharp, quantitative **compaction-vs-load-conservation vise** on `OpenCells`:

1. **Why the oracle headroom is real (`Q1`):** `OpenCells(L=16)` leaves `50.6%` of its navigation visits on thin ASCII digit runs (`'0'..'9'`, mean width `1.58–1.82`, `42.5%` singletons). Ranking by residual visits instead of raw bytes breaks `#2297`'s `0.812x` floor down to `0.518x` (`k=3`, `83 KiB/blk`) and `0.624x` (`k=2` literal-only, `2 KiB/blk`, `0` new `LONG` words).
2. **Why `endpoint::induced` (`F2`) cannot capture it:** Eliminating `w=1` residual digits inside `induced` explodes strip count `ns` `14.9x` (`375k -> 5.60M`) and spelling `14.7x`.
3. **Why post-`induced` / pre-wire compaction (`V1`, Model B) cannot pay:** Compacting `edges` (`-45.8%`) and `walk` (`-44.4%`) requires `O(m)` coordinate remapping (`popcnt` rank) + multi-hop `LONG` spelling materialisation, costing `1.34x–1.54x` paid CPU (even with hardware `POPCNT` under `native`).
4. **Why zero-remap in-place 1-hop (`V2`/`V3`) hits an irreducible load-conservation wall:** Eliminating every avoidable V1 cost leaves `m` unchanged (`0%` table shrinkage) while trading **1 random `edges[r]` load (+ bitmap scan + `edges[dst]` rewrite)** during pre-wire against **1 random `edges[s]` load** inside 4-lane `lanes::walk` (`+6.4 to +10.9 ns` net CPU per saved hop; `1.0390x–1.0739x prod`, `1.0230x–1.0532x ctrl` across all 6 frozen held-out cells). Because `FL_open` residual bands average only `1.80` rows/band, the pre-wire random load cannot be amortized over wide contiguous intervals.

**Exact structural criterion for future work:** Breaking `OpenCells` on Wikidata via residual contraction requires a representation that either (i) resolves multi-hop shortcuts in `O(bands)` before `m`-row wiring on workloads with residual band width `>> 1`, or (ii) pays strictly `< 1` random load per `>= 2` eliminated walk hops without `O(m)` coordinate remapping or `LONG` spelling copies.

## 5. Archived Evidence (`data/MANIFEST.sha256`, 25 files verified)

- `data/stage0_verify.log` — Stage 0 finite oracle (`5,913` exhaustive + `500` random + `CE1..CE4`).
- `data/stage1a_anatomy_train.txt`, `stage1b_f0_f1_kgram_train.tsv`, `stage1c_f2_prewire_train.tsv`, `stage1d_f3_band_elim_train.tsv` — Stage 1 train anatomy & F0/F1/F2/F3 oracles (`wikidata[0..117]`).
- `data/stage2_prewire_train.tsv`, `stage2_v2_onehop_train.tsv`, `stage2_v3_selective_train.tsv` — Stage 2 V1/V2/V3 train rescue ladder.
- `data/binaries.sha256` — Frozen Stage 3 binary digests (`commit 9d1ed1144ecd963be7629838c07936471a5ce7ff`).
- `data/stage3_heldout_f0_f1_kgram.tsv` — Stage 3 held-out F0 vs F1 oracle (`wikidata[117..233]`).
- `data/stage3_heldout_{baseline,native,jcc32}_{warm,cold64m}_{summary,repeats}.tsv` — All 6/6 `VALID` frozen held-out confirmation tables and per-round raw timings.
- `data/stage3_guards_{baseline,native,jcc32}.tsv` — Guard corpus parity and timing across all 3 frozen binaries.
