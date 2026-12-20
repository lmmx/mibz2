# Counterexample Search Over Decoder Counting Claims (20 December 2026)

*Owner direction, 20 December 2026: hunt for cheaper exact bzip2/BWT decoders by counterexample search over counting claims — the upper-side dual to `explore--decoder-floor` (`ca95e3fcf`, PR #3830), which proved input-probe and flat-output lower bounds from below.*

- **Hold:** `explore--decoder-counterexample-search` (session `d1d88044f332`, mechanism `counterexample-counting-claims`, draws-on `08237c70:research/lean-bwt` and `08237c70:research/cost-map`)
- **Branch:** `research/decoder-counterexample-search` (based on `origin/master` `ca95e3fcf`)
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` (`21f17ee6f`, `windows/wikidata-20261019`), SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`libbzip2_parity: true`; 431 blocks: 233 Open = `209,697,662 B`, 198 non-Open = `8,895 B` = `0.00424%`)
- **Toolchain:** `rustc 1.99.1`, Lean `v4.37.1` (`lake build`: `1,891/1,891` jobs, 0 errors, 0 warnings, 0 `sorry`), `z3-solver 5.5.0`
- **Verdict:** **0 generalized witnesses clear `≥ 3%` paid in `research/cost-map/plan.py` against any actual parent (`10t_par_fused`, `worker-kernel-stack`, or `stack + split-flatq + A1`).** No `src/` edits, no queued i9 recipe.

---

## 1. Small-World Setup (`SmallDec` & Enumerated Universe)

- **DSL & baselines:** [`small_dec.py`](../research/explorations/decoder-counterexample-search/small_dec.py) defines `DecCost` (tracking `huff_reads`, `mtf_moves`, `mtf_syms_mat`, `w127_splits`, `bwt_reads`, `rank_queries`, `dep_row_visits`, `elim_steps` with all 4 `StepKind` counts and `zorich_batches`, `words_built`, `word_bytes_built`, `surviving_word_bytes`, `edges_wired`, `tour_codes_mat`, `bytes_written_indiv`, `word_copies`, `word_bytes_copied`, `backref_copies`, `backref_bytes`, `settle_bytes`, `rle1_quartets`), executable overlapping `copy_prev(dist, len)` (allowing `dist < len` for periodic stretches), and three exact reference programs:
  - `run_plain_tvec` (standard T-vector / `ψ`-chase)
  - `run_mibz2_ofcol` (pure `LeanBwt.WordIET.ofColumn` + `elimToWidth` + `tourReadout`)
  - `run_mibz2_open` (Open `limit`-strip auxiliary `WordIET` with exact `inv_wire(flip_eval(j))` readout)
- **Universe enumerated ([`enumerate_blocks.py`](../research/explorations/decoder-counterexample-search/enumerate_blocks.py) → `results/small-world-baseline.json`):**
  - **Valid BWT blocks (`4,883` strings):** `q=2, n=1..8` (all `510`), `q=3, n=1..7` (all `3,279`), `q=3, n=8` (`1,094` symmetry-reduced orbits from `6,561`). `100%` exact decode across all three baselines.
  - **Arbitrary / malformed columns (`2,283` `(L, orig_ptr)` pairs):** `q=2, n=1..6` (`504` pairs), `q=3, n=1..5` (`1,647` pairs), including multi-cycle `LF` permutations and `RunUnfinished` errors. `100%` exact decode.
- **Exact `LeanBwt.Cost` verification:**
  - `enumerate_blocks.py` cross-check: `6/6 OK`, `0` mismatches.
  - `research/cost-map/lean_verify.py`: **`22/22` exact match** with `LeanBwt.Cost`.

---

## 2. Counting Claims: Complete SAT/UNSAT Map (Global + B1–B7)

Scripts: [`search_front_and_elim.py`](../research/explorations/decoder-counterexample-search/search_front_and_elim.py), [`search_chase_and_spell.py`](../research/explorations/decoder-counterexample-search/search_chase_and_spell.py).
Machine-readable outputs: `results/witnesses.json` (10 entries), `results/conjectured_bounds.json` (7 bounds for `explore--decoder-floor`).

| Claim | Stage / Cost Kind | Small-World Verdict | Key Evidence / Counterexample Witness |
|---|---|---|---|
| **C1.1** | BWT probes (`bwt_reads`) given known histogram + `orig_ptr` | **REFUTED (SAT)** (`W9`) | Last unseen letter class is forced (`≤ n-1`); on valid BWTs single-cycle constraint cuts worst-case strictly below `n-1` (`n=6, hist=[4,2], orig_ptr=1` → **`1` probe**). On arbitrary `L`, balanced binary histograms still force `n-1` (`LB-C1.1-ARB`). |
| **C1.2** | Retained set size (`dep_row_visits = m`) under max word length `W` | **REFUTED (SAT)** (`W6`) | Z3 optimal cycle cover saves **`19.65%`** of retained rows over Open `m` across `1,098` single-cycle blocks (`q=2 n=3..8, q=3 n=3..6`). Witness: `text=[0,0,0,0,1,1,0,1]`, `W=4`, `open_m=4`, `|A|=2`. Tight floor `|A| ≥ ceil(n/W)` (`LB-C1.2-CYCLE-COVER`). |
| **C1.3** | Chase visits (`dep_row_visits ≥ m`) even with `copy_prev` | **REFUTED (SAT)** (`W4`/`W5`) | Periodic folding beats Open on **`92` valid** & **`384` arbitrary/malformed** `(L, orig_ptr)` pairs (`p` visits + `copy_prev(p, n-p)` — **sound without BWT validity!**). Parallel-run `copy_prev` beats Open on **`254` primitive single-cycle** blocks (e.g. `(01)^k 0`: `3` ops vs `2k+1`). |
| **C2.1** | Huffman non-EOB symbols inspected (pre-RLE1) | **UNSAT** (`LB-C2.1-PRE`) | **`0` skippable symbols** across valid BWTs (`q=2 n=1..7, q=3 n=1..5`) pre-RLE1. Matches `decoder-floor`'s `everyBit` vs post-RLE1/fixed-alphabet wildcard separation. |
| **C2.2** | MTF list updates (`mtf_moves`) | **REFUTED (SAT)** (`W3`) | Disjoint consecutive `(s=2, s=2)` pairs cancel (`τ₁² = id`, Z3-proved on `q=8`), saving **`26.07%`** of moves in small world (`text=[0,0,0,1,1,0,1]`: `6 → 0`). Any `{0,1,2}` segment leaves `mlist[2..]` invariant. Sharpness: Z3 proved `τ₁τ₂ ≠ τ₂τ₁` (`LB-C2.2-NONCOMM`). |
| **C2.3** | Materialized MTF→Pass1 records (`mtf_syms_mat`) | **REFUTED (SAT)** | Width-127 capping creates `floor((w-1)/127)` avoidable splits; for Induction alone, thin runs collapse to `GapProfile` (`1,150/2,046` runs in `q=2 n=2..8`). Sharpness: zero-gaps cannot be dropped (`witnessL1` vs `witnessL2`, `LB-C2.3-ZEROGAP`). |
| **C3.1** | Right-end `WordIET.step` optimality (bilateral L/R) | **REFUTED (SAT)** (`W1`) | Bilateral L/R beats right-end on **`62` blocks (steps `-1.95%`)**, **`684` (puts)**, **`727` (put_bytes)**. Scaling witness `L = 1 :: 0^k`: right-end writes `k(k+3)/2` eager bytes vs **`2` bytes** left-end (`35 vs 2` at `k=7`). Note: step count remains monotone (`LB-C3.1-COST-MONOTONE`). |
| **C3.2** | Unit `WordIET.step` vs Euclidean divmod | **REFUTED (SAT)** (`W2`) | On skewed runs `max(w_x, w_y) ≥ 2·min(w_x, w_y)`, divmod saves **`11.29%` steps**, **`13.17%` puts**, **`12.49%` put_bytes** across `3,784` blocks (`L=[1,0^7]`: `7 → 2` steps, `35 → 15` bytes). |
| **C3.3** | Eager `FlatTape` / surviving word bytes | **REFUTED (SAT)** (`W7`) | **`73.8%` dead tape bytes** (`40,027` eager vs `10,486` surviving); LZ factor-sharing beats even surviving word bytes by **`45.13%`** (`10,486 → 5,754` literal bytes). |
| **C4.1** | Individual 1-byte writes (`emit_byte`) vs literal rows | **REFUTED (SAT)** on 793 blocks; **aggregate negative** | Pure `copy_prev` (without Open's dict) cuts `emit_byte` on `793/3,784` blocks (`0^8`: `8 → 1`), **but** aggregate is `-38.61%` (`16,255` vs `11,727`) because Open's `WordIET` emits first occurrences of strip words via `copy_word`. Hybrid check (omitting `L[thin_dom]` prefix byte from `dict_w`): `931` beats, `-17.24%` aggregate; with full `(L[thin_dom],) + word[a]` words, hybrid is monotone `≤ Open`. |
| **C4.2** | RLE1 scanning & byte-wise CRC32 (`settle_bytes`) | **REFUTED (SAT)** (`W8`) | Clean-word RLE1 bypass: **`0` mismatches** on `3,307/3,789` blocks with max run `< 4` (`LB-C4.2-CLEAN-RLE1`). Periodic `u^k` CRC takes `O(log k)` GF(2) squarings. Sharpness collisions (`n=10` valid & `n=5` `RunUnfinished`) verified. |

---

## 3. Generalized Lean 4 Proofs (Zero `sorry`, Standard Axioms Only)

Modules under `research/lean-bwt/LeanBwt/Counterexample/`, exported from `research/lean-bwt/LeanBwt.lean`:
- **`lake build`:** `1,891/1,891` jobs succeeded, **0 errors, 0 warnings, 0 `sorry`**.
- **[`verify_lean.py`](../research/explorations/decoder-counterexample-search/verify_lean.py):** **`22/22` headline theorems** depend exclusively on `[Classical.choice, Quot.sound, propext]`; **`6/6` runtime `#eval` cross-checks** match `small_dec.py` exactly.

| Module | Theorems | Generalized Statement |
|---|---|---|
| [`SmallDec.lean`](../research/lean-bwt/LeanBwt/Counterexample/SmallDec.lean) | `copyPrev_length`, `copyPrev_prefix`, `copyPrev_getElem`, `elimToWidth_word_pos`, `baselineCostOfIET_steps_eq_sum`, `baselineCostOfIET_depVisits_eq_m` | Exact overlapping `copyPrev` semantics (`buf[|buf|-dist + j % dist]`) and bridge to `LeanBwt.Cost` (`elimToWidth`, `readoutTourLength`). |
| [`Witnesses.lean`](../research/lean-bwt/LeanBwt/Counterexample/Witnesses.lean) | `rightEndEagerBytes_eq`, `quadratic_vs_const_put_bytes` | **W1:** On `1 :: 0^k` (`k ≥ 2`), `2 < k(k+3)/2` eager tape bytes. |
| [`Witnesses.lean`](../research/lean-bwt/LeanBwt/Counterexample/Witnesses.lean) | `divmod_steps_lt_unit`, `copyPrev_repeat_getElem`, `copyPrev_repeat_eq` | **W2:** `copyPrev u |u| (r·|u|) = replicate (r+1) u`; `1 < q` steps for all `q ≥ 2`. |
| [`Witnesses.lean`](../research/lean-bwt/LeanBwt/Counterexample/Witnesses.lean) | `mtfMove1_eq`, `mtfMove1_involution`, `mtf_toggle_preserves_tail`, `mtf_noncomm_sharp` | **W3:** `τ₁² = id`, `{0,1}` segments preserve `s.drop 2`, and `τ₁τ₂ ≠ τ₂τ₁` on `[0,1,2]`. |
| [`Witnesses.lean`](../research/lean-bwt/LeanBwt/Counterexample/Witnesses.lean) | `walkOrbit_periodic_eq`, `periodic_visits_lt` | **W4:** For ANY `ψ, L, origPtr` with `ψ^[p] origPtr = origPtr` (`0 < p ≤ n`), `p` visits + `copyPrev` reproduces exact `n`-step orbit (sound on arbitrary/malformed inputs). |
| [`Witnesses.lean`](../research/lean-bwt/LeanBwt/Counterexample/Witnesses.lean) | `copyPrev_alt_eq`, `alt_ops_lt_visits` | **W5:** 3-op `altProg k` spells alternating `(01)^k 0` for all `k ≥ 2` (`3 < 2k+1`). |
| [`Witnesses.lean`](../research/lean-bwt/LeanBwt/Counterexample/Witnesses.lean) | `cycleCover_card_ge`, `cycleCover_gap_witness` | **W6:** Any cycle cover with max segment `≤ W` satisfies `sum ≤ |A|·W`; witness `2 < 4` at `n=8, W=4`. |
| [`Witnesses.lean`](../research/lean-bwt/LeanBwt/Counterexample/Witnesses.lean) | `unrle_clean_eq` | **W8:** Clean list (no 4 equal consecutive bytes) satisfies `unrleScalar fuel l = some l`. |

---

## 4. Reality Check on 233 Open Wikidata Blocks & `plan.py` Pricing

Safe-Rust `#![forbid(unsafe_code)]` census ([`census/src/main.rs`](../research/explorations/decoder-counterexample-search/census/src/main.rs), 0 compiler warnings) matched `research/cost-map/results/i9-prices.json` to **0 residual** on all 10 checked totals:
`open_n = 209,697,662`, `m = 26,567,581`, `steps = 2,668,970` (`sc=0, bw=632,144, tw=1,049,954, eq=986,872`), `strips = 755,021`, `mtf_runs = 16,320,934` (`15,141,602` maximal + `1,179,332` `w127` splits), `out_bytes = 209,691,304`, `rle1_runs = 12,026`, `non_open = 198` blocks (`8,895 B` = `0.00424%`).

Pricing ([`price_witnesses.py`](../research/explorations/decoder-counterexample-search/price_witnesses.py) → `results/price-witnesses.txt`, pin `ca95e3fcf`, `COMPOSITION_OVERLAP_ALPHA = 0.1641`):
Parents: `10t_par_fused` (`110.04 ms` plan.py / `109.08 ms` meas `#3762`; 3% gate `≤ 106.74 ms`), `worker-kernel-stack` (`102.47 ms` plan.py / `101.13 ms` meas `#3772`; 3% gate `≤ 99.39 ms`), `stack + split-flatq + A1` (`94.49 ms` meas `#3786`, KEEP `#3822`; 3% gate `≤ 91.66 ms`).

| Witness | Real 233-Block Census | FREE Ceiling vs `par_fused` / `stack` / `A1` | PAID Estimate vs `par_fused` / `stack` / `A1` | Gate Verdict |
|---|---|---|---|---|
| **W1** rev-elim | `steps 2.67M → 2.88M (+8.07%)`, `put_bytes 35.94M → 40.01M (+11.32%)`, `surv` unchanged | `+0.88%` / `+0.62%` / `+0.99%` | regresses | **FAIL** (worse on real data!) |
| **W2** divmod | `q≥2` occurs `1.22M`× (`max_q=28,121`), **but** consecutive same-pair steps saved = **`5`** (`0.00%`!)* | `-0.00%` / `-0.00%` / `-0.00%` | `+2.02%` / `+1.81%` / `+2.26%` | **FAIL** (0% hit rate) |
| **W3** `s=2` cancel | `s=2 = 2.20M (14.53%)`, disjoint `(2,2)` = `354,314` (`708,628` moves = `4.68%`) | `-0.16%` / `-0.15%` / `-0.15%` | `+2.70%` / `+2.42%` / `+3.02%` | **FAIL** `< 3%` even free |
| **C2.3** `w127` merge | `1,179,332` splits (`7.23%` of `mtf_runs`) | `-0.99%` / `-1.06%` / `-0.78%` | — | **FAIL** `< 3%` even free |
| **W4** periodic fold | **`0/233` Open**, **`0/198` non-Open** multi-cycle | `0.00%` | `0.00%` | **FAIL** (0% applicability) |
| **W5** LZ32k `copy_prev` | `lits = 15.04M (7.17%)`, `copies = 5.49M`, `cov = 92.83%`; `lit→lit = 19.21M (72.32% m)` | **`-16.64%` / `-13.37%` / `-15.57%`** *(parse=0)* | **`+0.05%` / `+1.61%` / `+0.06%`** *(parse=0!)* | **TRIGGERED MEASURED BENCH** |
| **W6** 2-step cycle cover | `8,778,688` greedy `lit→lit` matching pairs (`33.04%` of `m`), `sum ceil(n/max_W) = 322,071` | **`-7.71%` / `-6.88%` / `-5.72%`** *(ctor=0)* | `-0.13%` / `+1.27%` / `+3.31%` *(96 ms×4 ctor)* | **TRIGGERED MEASURED BENCH** |
| **W7** dead-tape / reuse | `24.70 MB (68.71%)` dead tape; `63,367` distinct LONGs (`6.73 MB` vs `170.46 MB` = `25.3×` reuse) | `-1.97%` / `-1.38%` / `-1.85%` | `-0.23%` / `+0.18%` / `-0.22%` | **FAIL** `< 3%` even free |
| **W8** clean RLE1 | `368,339/368,716 (99.90%)` clean words; `22,090/25,630 (86.19%)` clean 8 KiB tiles | already shipped | CRC combine `14.7 ns > 9.5 ns/LONG` | **ALREADY SHIPPED / STOP** |
| **W9** forced suffix | `7,974 / 209.70M` rows (`0.00380%`) | `-0.00%` | — | **FAIL** (negligible) |

*\*Note on W2:* `WordIET.step` moves `x` behind `y` when `w_x < w_y`, so the same pair `(x, y)` collides consecutively only `5` times on Wikidata; `zorich_batches = 1,644,697` captures `1,024,273` same-direction steps involving *different* pairs `(x₁, y), (x₂, y), ...` against a wide strip `y`.

### 4.1 Measured-Price-First Microbenchmark (W5 & W6 on All 233 Open Blocks)

Because **W5** and **W6** had FREE ceilings `≥ 3%`, we measured their actual per-op costs first via safe-Rust `#![forbid(unsafe_code)]` [`kernels/src/main.rs`](../research/explorations/decoder-counterexample-search/kernels/src/main.rs) (interleaved forward/reverse `n=9`, exact FNV-1a checksum parity on all 233 blocks, `results/measured-op-prices.txt`, `results/price-witnesses-measured.txt`). All `plan.py` figures below using VM prices are explicitly **`[DERIVED]`**:

- **`MEMCPY_REF_X1`:** `26.218 ms ×1` (`0.125 ns/out_byte`, `104.87 ms ×4`; `4.43×` slower than i9's `0.0282 ns/B`).
- **`W5_LZ32K_DECODE_X1` (`20,518,046` tokens):** **`129.146 ms ×1` = `516.58 ms ×4`** (`6.294 ns/token`, `0.616 ns/out_byte` — **2.92× slower** than our initial `1.5 ns/copy + 2.0 ns/lit` paper guess!).
- **`W5_LZ32K_ENCODE_X1` (optimistic text-hash proxy lower bound):** **`716.859 ms ×1` = `2,867.43 ms ×4`** (`3.419 ns/out_byte`).
- **`W6_2STEP_PASS_X1` (`8,778,688` pairs over `26,567,581` rows):** **`131.181 ms ×1` = `524.72 ms ×4`** (`4.938 ns/row`, `14.943 ns/pair`).

| `[DERIVED]` Measured Re-Pricing vs `10t_par_fused` (`110.04 ms`) | Wall (ms) | `Δ` vs `par_fused` | `cpuΔ` (×4) |
|---|---:|---:|---:|
| `W5` LZ32k decode raw VM (`516.6 ms ×4`, parse = 0) | `144.09` | `+30.95%` | `+340.52` |
| `W5` LZ32k decode `2×` i9-scaled (`258.3 ms ×4`, parse = 0) | `118.26` | `+7.47%` | `+82.23` |
| `W5` LZ32k decode `4.43×` memcpy-scaled (`116.5 ms ×4`, parse = 0) | `105.07` | `-4.52%` | `-59.50` |
| `W5` LZ32k decode + hash-proxy `4.43×` (`763.5 ms ×4`) | `168.79` | `+53.39%` | `+587.48` |
| `W6` 2-step pass raw VM (`524.7 ms ×4`) | `156.04` | `+41.80%` | `+460.01` |
| `W6` 2-step pass `4.43×` memcpy-scaled (`118.4 ms ×4`) | `115.41` | `+4.88%` | `+53.69` |

**Takeaway:** The measured-price-first gate killed both surviving FREE ceilings cleanly before writing a single line of `src/`. Even under an extreme `4.43×` scaling of VM→i9 speed, W6 loses `+4.88%` and W5 (once any parse cost is charged) loses `+53.39%` — matching `dead-ends.tsv` row 28 (`96 ms ×4` constructor for W6) and `phi-copy` (`7.19%` literals before resolution for W5).

---

## 5. Cross-Reference with Parallel Lower-Bound Session (`explore--decoder-floor`, #3830)

`explore--decoder-floor` (`ca95e3fcf`, `research/explorations/decoder-floor/Floor.lean` and `README.md`) proved from below that exact bzip2 decoding forces `733,009/740,934` aligned 64B input lines and `838,800,784` output byte deliveries (`14.541` active ms at F0 tariffs), and **zero** positive universal intermediate count from format alone. Our dual search from above explains *why* both sides agree and pins down the exact gap:
1. **Shared witnesses:** Both sessions independently constructed clean-word RLE1 bypass (`W8` / `unrle_clean_eq`), periodic `copy_prev` folding (`W4` / `walkOrbit_periodic_eq`), and `w127` / thin-run erasure (`C2.3`). Our `W4` theorem generalizes `decoder-floor`'s fixed-template `(AB)^m` family to **any** permutation `ψ`, column `L`, and period `p`.
2. **Conjectured bounds handed to `explore--decoder-floor` (`results/conjectured_bounds.json`):**
   - `LB-C2.1-PRE`: 0 single-symbol replacements preserve pre-RLE1 valid BWTs (clean complement to `everyBit` vs post-RLE1 wildcard).
   - `LB-C1.1-ARB`: Balanced arbitrary binary columns force `n-1` adaptive probes even with known histogram.
   - `LB-C2.2-NONCOMM`: `τ₁τ₂ ≠ τ₂τ₁` (matches `FrontRigidity.lean`).
   - `LB-C2.3-ZEROGAP`: Zero-gap positions cannot be dropped from `GapProfile` (`witnessL1`/`witnessL2`).
   - `LB-C1.2-CYCLE-COVER`: Any retained set with max step `≤ W` satisfies `|A| ≥ ceil(n/W)` (proved in `Witnesses.lean`).
   - `LB-C4.2-CLEAN-RLE1`: RLE1 is identity iff max run `< 4`.
   - `LB-C3.1-COST-MONOTONE`: Open question for `decoder-floor` — tight lower bound on `elim_steps` as a function of `(n, m, r)`.
3. **Where no cheaper decoder exists (on real Wikidata blocks):** Reversing elimination order regresses (`+8.07%` steps / `+11.32%` bytes); `WordIET` single-pair Euclidean divmod saves literally `5` steps out of `2.67M`; periodic folding applies to `0/431` blocks; forced histogram suffixes cover `0.0038%` of rows; and both `W5` (LZ32k `copy_prev`) and `W6` (2-step cycle cover) are defeated by acquisition/parse cost (`763.5 ms ×4` and `118.4–524.7 ms ×4` respectively) once real per-op prices are measured.
