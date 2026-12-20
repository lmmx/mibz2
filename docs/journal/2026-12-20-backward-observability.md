# Backward Observability Quotients Across Every Decoder Boundary (20 December 2026)

*Owner direction, 20 December 2026: work backwards from what the decoder needs to know (output bytes, accept/reject and error kind, block CRC) across every stage boundary. Discover the coarsest Myhill–Nerode quotients from data, prove them and their sharpness counterexamples in zero-`sorry` Lean 4 under `research/lean-bwt/LeanBwt/Observability/`, push them upstream, and price whether any removes a pass or intermediate with `research/cost-map/plan.py` (`COMPOSITION_OVERLAP_ALPHA = 0.1641`).*

- **Hold:** `explore--backward-observability-2026-12-20` (session `0921a1bc1379`, mechanism `backward-observability-quotients`)
- **Branch:** `research/backward-observability-2026-12-20` (from `origin/master` `2bcd463b`)
- **Corpus:** `corpora/wikidata.bz2` rebuilt from `origin/bench-data` (`windows/wikidata-20261019`), SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks: 233 Open = `209,697,662 B`, 198 non-Open = `8,895 B` = `0.00424%`)
- **Toolchain:** `rustc 1.99.1`, Lean `v4.37.1` (`lake exe cache get` + `lake build`: `1,869/1,869` jobs, 0 errors, 0 warnings, 0 `sorry`), `lean_verify.py` `22/22` exact match, `test_plan.py` pass.
- **Parallel session check (`docs/journal/2026-12-20-decoder-algebra.md`):** Found on `origin/research/decoder-algebra` (`6e8d7514bf4aacbc9cd43dfa23cd33e0ade1dff5`, hold `decoder-composition--decoder-algebra`). That session builds Lean stage specs (`Decoder.lean`, `Laws.lean`, `Program.lean`) using `WordIET.ofColumn`, `elimToWidth`, `flip.eval`, `readoutTourLength`, and streaming RLE1+CRC, and explicitly notes: *"Import landed Observability laws without duplicating the quotient proofs."* Our `LeanBwt/Observability/` modules reuse those exact `LeanBwt` primitives directly.

---

## Round 1 — Exhaustive Myhill–Nerode Survey & 431-Block Wikidata Census (B1–B8)

Artifacts:
- Exhaustive small-block script & output: `research/explorations/backward-observability-2026-12-20/survey_boundaries.py` → `survey-small-blocks.txt` (reuses `research/synthesis/cut-cocycle-decoder/cutglue.py` at B7; does not re-prove the RLE1 cut monoid `tag × ℤ²`).
- Real 431-block Wikidata safe-Rust census (`#![forbid(unsafe_code)]`, 0 compiler warnings): `research/explorations/backward-observability-2026-12-20/harness/` → `census-431.txt`.
  - **Exact 0-residual match vs `research/cost-map/results/i9-prices.json`:** `open_n = 209,697,662`, `m = 26,567,581`, `steps = 2,668,970` (`sc = 0`, `bw = 632,144`, `tw = 1,049,954`, `eq = 986,872`), `strips = 755,021` (after `orig_ptr` split), `total_run_recs = 16,320,934` (`15,141,602` maximal + `1,179,332` w127 continuations), `lit_rows = 21,672,913`, `inl_rows = 3,186,535`, `long_rows = 1,708,133`, `out_bytes = 209,691,304`, `rle1_runs = 12,026`, `non_open = 198` blocks (`8,892` post-RLE1 bytes).

### 1.1 Exhaustive Small-Block Myhill–Nerode Results (`survey-small-blocks.txt`)

| Boundary | Test Range | Built `|S|` | Observed `|Q|` | Ratio `|S|/|Q|` | Bit Gap | Key Structural Finding |
|---|---|---:|---:|---:|---:|---|
| **B1** Huffman→MTF | `q=2,n=5` whole (post-RLE1) | `170` | `32` | `5.31×` | `2.41 b` | Unused `in_use` tail + multi-cycle collapse |
| **B1** Huffman→MTF | `q=3,n=4` whole (post-RLE1) | `528` | `79` | `6.68×` | `2.74 b` | Unused `in_use` tail + multi-cycle + RLE1 |
| **B1** Huffman→MTF | MTF cut state (`q=2,3`) | `2, 6` | `2, 6` | **`1.00×`** | `0.00 b` | **RIGID:** full active perm `S_q` survives every cut |
| **B2** MTF→Pass 1 | valid BWT `q=2,n=7` / `q=3,n=5` pre-RLE1 | `128, 243` | `128, 243` | **`1.00×`** | `0.00 b` | **RIGID:** bijective on valid BWTs pre-RLE1 |
| **B2** MTF→Pass 1 | valid BWT `q=3,n=5` post-RLE1 | `243` | `240` | `1.01×` | `0.02 b` | RLE1 collapses 3 pairs (`RunUnfinished` partial-output match) |
| **B2** MTF→Pass 1 | arbitrary `L` split runs `q=2,n=6` | `2,916` | `64` | `45.56×` | `5.51 b` | Split run records + off-orbit rows unobservable |
| **B2** MTF→Pass 1 | prefix `L[0..4]` `q=2` (`+1` suffix) | `16` | `16` | **`1.00×`** | `0.00 b` | **RIGID:** every byte of `L` observed before EOB |
| **B3a** Pass 1→Induction | `q=2,n=7,lim=1` (gap quotient) | `126` | `106` | `1.19×` | `0.25 b` | Forgets ALL thin bytes/run splits; **0 collisions** when zero-gaps kept |
| **B3a** Pass 1→Induction | `q=3,n=5,lim=1` (gap quotient) | `195` | `92` | **`2.12×`** | `1.08 b` | Forgets ALL thin bytes/runs; elim-trace-only is `4.15×` (`47` classes) |
| **B3a** Pass 1→Induction | `q=2,n=8,lim=1` (zero-gaps kept vs dropped) | `254` | `254` / `210` | `1.00×` / `1.21×` | — | **SHARP:** dropping zero-gaps causes **44 trace collisions**! |
| **B3b** Pass 1→Ind+Wire | `q=2,n=7` / `q=3,n=5` (full `L`) | `126, 195` | `126, 195` | **`1.00×`** | `0.00 b` | With Wiring included, thin bytes return |
| **B4** Induction→Wiring | `q=2,n=7,lim=1` `IET→func(Ψ,w)` | `124` | `83` | **`1.49×`** | `0.58 b` | **`dead_tape = 71.9%`** of `FlatTape` writes! |
| **B4** Induction→Wiring | `q=3,n=5,lim=1` `IET→func(Ψ,w)` | `86` | `42` | **`2.05×`** | `1.03 b` | **`dead_tape = 63.5%`**, `mergeable_bands = 2.9%` |
| **B5** Wiring→Chase | all perms `m=4,|Σ|=2` → orbit root | `1,536` | `22` | **`69.82×`** | `6.13 b` | `S_m` conjugation (`m!`) + off-orbit + period root |
| **B5** Wiring→Chase | single-cycle `m=4` → orbit root | `384` | `16` | **`24.00×`** | `4.58 b` | `m · (m-1)!` conjugation gauge freedom |
| **B6** Chase→Spelling | binary segmentations `n=6` → pre-RLE1 | `2,048` | `64` | **`32.00×`** | `5.00 b` | `2^(n-1)` word-boundary partitions collapse |
| **B7** Spelling→Settle | `q=2,n=10` pre-RLE1 → `(err,out,crc)` | `1,024` | `1,018` | `1.006×` | `0.01 b` | 6 collisions: `[a^4,0,a^4,1] ~ [a^4,1,a^4,0] → a^9` (`0x20d8c8fc`) |
| **B7** Spelling→Settle | `q=3,n=5` pre-RLE1 → `(err,out,crc)` | `243` | `240` | `1.012×` | `0.02 b` | 3 `RunUnfinished` collisions: `[0,1,1,1,1] ~ [0,2,2,2,2]` |
| **B8** Non-Open (`TVector`) | `q=2,n=7` / `q=3,n=5` pre-RLE1 | `896, 1,215` | `128, 243` | `7.00×, 5.00×` | `2.81, 2.32 b` | Off-orbit rows unobservable on multi-cycle blocks |

**B3a dropped-zero witness (`q=2, n=8, lim=1`):**
- `L₁ = (0,0,1,0,1,1,0,0)` → `('eq','tw','eq','tw','eq','sc')`
- `L₂ = (0,0,1,1,0,0,1,0)` → `('tw','bw','tw','eq','eq','eq','sc')`
Both have identical thick strips and identical positive gap list `(1, 1)`, yet completely different elimination traces! Zero-length gap positions are essential to soundness.

### 1.2 Real Wikidata 431-Block Census (`census-431.txt`)

| Boundary | Built Intermediate (1× Wikidata) | Observed / Quotient (1× Wikidata) | Gap on Real Data |
|---|---|---|---|
| **B1** Huffman→MTF | `24,971,004` Open syms (`39.36%` `RUNA/RUNB`), `20,533` `in_use` bytes | `20,533` used bytes (`0` unused tail entries) | **`0.00%` unused `in_use`**; MTF perm rigid |
| **B2** MTF→Pass 1 | `16,320,934` capped run records (`1,179,332` w127 splits); `0` multi-cycle | `15,141,602` maximal runs (`755,015` thick + `14,386,587` thin) | **`7.23%`** w127 split records |
| **B3** Pass 1→Induction | `14,386,587` thin runs (`28.77 MB` as 2B recs); `m = 26,567,581` `u16` queue entries | Ind alone: `1,047,953` nz gaps (`1,510,508` slots; `27.9%/33.4%` zero); `12,180,987` (`45.85%` of `m`) are `+1` ramp steps | **13.7×** fewer Ind entries (9.5× w/ zeros); **45.85%** ramp redundancy in `OutQ16` |
| **B4** Induction→Wiring | `2,221,584` tape puts (`35,940,635 B`); `816,102` raw bands (`54.82%` lit1); `368,716` non-lit bands | `11,244,463 B` surviving words (`10,137,587 B` LONG); **`593,656`** true merged bands (`584,712` aux); `135,211` distinct non-lit words (`2.73×`) | **`68.71%` dead tape** (`71.56%` long-vs-put!); **`27.26%` mergeable bands** |
| **B5** Wiring→Chase | `m = 26,567,581`, `links = 106.27 MB` (`4 B/row`); `0` unreachable | `21,672,913` (`81.58%`) lit rows determined by `F_kept`; **`7,122,743` (`26.81%` of `m`)** in 1 greedy 2-step lit-in/out indep set! | `S_m` gauge + **`81.58%` lit payload** + **`26.81%` 2-step contractible** |
| **B6** Chase→Spelling | `26,567,581` tour codes (`53.14 MB` at 2B/code) | `209,697,662` spelled bytes; `21,672,913` (`81.58%`) codes are 2B→1B literals | **81.58%** of tour codes expand to just 1B |
| **B7** Spelling→Settle | `209,697,662` pre-RLE1 bytes; `12,026` quartets; `25,630` 8 KiB tiles | `209,691,304` out bytes; **`0` non-canonical quartets**; `22,090` (`86.19%`) clean 8 KiB tiles | Already captured by L1 fused `spell_settle` (`-44%` cycles!) |
| **B8** Non-Open (`198` blk) | `n = 8,895`, `tvec = 35,580 B`, `6,484` runs | `8,892` out bytes (`0.00424%` total), `0` multi-cycle, `0` unreachable | Negligible on Wikidata (`0.58–0.89 ms` ×4) |

### 1.3 Weighted Boundary Ranking (i9-10900K `research/cost-map/results/i9-prices.json`)

| Rank | Boundary | Downstream Stage Cost (10T `stream` ms ×4 / 1T % share) | Observed vs Built Gap | Status / Round 2 Action |
|---:|---|---:|---|---|
| **1** | **B4** Induction→Wiring | `induction` `189.04 ms` + `wiring` `48.09 ms` = **`237.13 ms`** (18.7% 1T) | **`68.71%` dead tape writes** (`24.7 MB/blk×4`), **`27.26%` mergeable bands**, `54.82%` lit1 bands | **PROVE in Lean (`InductionWiring.lean`)** |
| **2** | **B3** Pass 1→Induction | `pass1` `122.29 ms` (+ feeds `189.04 ms` induction) = **`122.29 ms`** (10.6% 1T) | **13.7×** thin-run vs gap-entry collapse, `7.23%` w127 splits, `45.85%` `OutQ16` ramp steps | **PROVE + Push Back to MTF (`Pass1Induction.lean`)** |
| **3** | **B5** Wiring→Chase | `chase` `147.74 ms` + `wiring` `48.09 ms` = **`195.83 ms`** (16.3% 1T) | **`26.81%` 2-step contractible `m`**, `81.58%` `F_kept`-redundant lit bytes, `S_m` gauge | **PROVE in Lean (`WiringChase.lean`)** — note `#3813` Bridge A/I STOP on packed `edges` |
| **4** | **B6** Chase→Spelling | `spell_settle` `231.66 ms` (13.3% 1T sep; 22.4% fused) | `81.58%` 2B→1B literal codes; `2^(n-1)` segmentation collapse | **PROVE in Lean (`ChaseSpelling.lean`)** — check `dead-ends.tsv` rows 35–36 |
| **5** | **B7** Spelling→Settle | `rle1+crc` fused in `231.66 ms` (`20.5%` 1T sep!) | `86.19%` clean tiles (shipped); `0` non-canonical quartets; RLE1 cut monoid reused | **SHARPNESS ONLY** (fixed-`n` witnesses in `ChaseSpelling.lean`; reuse `cut-cocycle-decoder`) |
| **6** | **B2** MTF→Pass 1 | `mtf_rle2` `122.78 ms` (9.7% 1T) | `7.23%` w127 splits (fixed by `SplitMtf`); **0% valid-BWT gap** | **RIGIDITY LAW** (`FrontRigidity.lean`) |
| **7** | **B1** Huffman→MTF | `huffman_scan` `144.78 ms` (11.2% 1T) | `0.00%` unused `in_use`; **full `S_q` rigid across cuts** | **RIGIDITY LAW** (`FrontRigidity.lean`) |
| **8** | **B8** Non-Open route | `fallback_bwt` `0.89 ms` (0.05% 1T) | `0` multi-cycle / `0` unreachable on Wikidata (`0.00424%` bytes) | Deprioritized on Wikidata; guardrail note only |

*Round 1 takeaway:* Three boundaries — **B4 (`68.7%` dead tape + `27.3%` mergeable bands)**, **B3 (`13.7×` thin-run→gap collapse + push-back to MTF)**, and **B5 (`26.8%` 2-step literal-in/out contractible `m` + `S_m` gauge)** — dominate the weighted gap between what is built and what downstream stages actually observe. Round 2 formalizes all three (plus B6/B7 sharpness and B1/B2 negative rigidity laws) in standalone zero-`sorry` Lean 4 modules under `research/lean-bwt/LeanBwt/Observability/`.

---
## Round 2 — Machine-Checked Lean 4 Quotient Theorems, Counterexamples, Rigidity Laws, and Push-Back Proofs

All 6 standalone modules live under `research/lean-bwt/LeanBwt/Observability/` and are exported from `research/lean-bwt/LeanBwt.lean`:
- **`lake build`:** `1,881/1,881` jobs succeeded, **0 errors, 0 warnings, 0 `sorry`**.
- **`verify_observability.py`:** **`40/40` headline theorems** depend exclusively on standard axioms (`propext`, `Classical.choice`, `Quot.sound` — zero `sorryAx`); all runtime cross-checks passed (`LEAN_OBSERVABILITY_RUNTIME_OK`).
- **`lean_verify.py`:** **`22/22`** small-block checks still match `LeanBwt.Cost` exactly.
- **Parallel session compatibility:** Checked `origin/research/decoder-algebra` (`6e8d7514`): our `Run := ℕ × ℕ` matches `Decoder.Run`, `PushbackLaw` matches `Laws.refineData`, and every theorem reuses `LeanBwt`'s existing `WordIET`, `elimToWidth`, `tourReadout`, `bwtLast`, `bwtOrigPtr`, and `invertBWT_bwt` with zero duplication.

| Module | Boundary | Key Proved Theorems | Sharpness Counterexample / Rigidity Law | `Cost.lean` Effect |
|---|---|---|---|---|
| [`Basic.lean`](../research/lean-bwt/LeanBwt/Observability/Basic.lean) | Shared | `obsSetoid`, `IsCoarsestQuotient`, `not_coarser_of_witness`, `pushback_preserves_obs`, `iterate_stepCongruence` | Separates any pair with a concrete witness continuation | Schema only |
| [`Pass1Induction.lean`](../research/lean-bwt/LeanBwt/Observability/Pass1Induction.lean) | **B3** (+ B2→B3 push-back) | `scanDomAux_thin_byte_irrel`, `scanDomAux_thin_split_irrel`, `scanDomAux_gaps_sum`, `scanDomAux_gaps_len`, `gapProfile_isCoarsest`, **`mtfToDomGap_eq_scanDom`** (direct single-pass push-back!) | **`dropped_zero_gaps_not_sound`** (`witnessL1` vs `witnessL2`: identical strips & positive gaps, different `elimTraceOfProfile`!) | `rawRunRecordCount_eq_merged_add_w127` (`1,179,332` w127 splits) |
| [`InductionWiring.lean`](../research/lean-bwt/LeanBwt/Observability/InductionWiring.lean) | **B4** | `tourWords_eq_of_sameFuncView`, `tourReadout_eq_of_sameFuncView`, `funcView_isCoarsest`, `listBandMaps_perm`, `listBandMaps_mergeCoherentBands`, `step_preserves_funcView_rep` | `funcView_wordAt_separable_eq_len` (any differing `wordAt k` is separated by `(k, |w|, |w|)`); `dead_tape_strict_gap_witness` (`3 < 5`) | `mergeCoherentBands_length_le` (`-27.26%` bands); `step_activeWordBytes_le` (`68.71%` dead tape!) |
| [`WiringChase.lean`](../research/lean-bwt/LeanBwt/Observability/WiringChase.lean) | **B5** | `orbitOutput_isCoarsest`, **`orbitOutput_conj`** (`S_m` gauge freedom), **`orbitOutput_off_orbit`** (unreachable cycles invisible) | `orbitOutput_not_coarser` (differing prefix at `k` separated by `n = k`) | `contraction_drops_retained_count` & `contraction_strictly_reduces_m` (`-26.81%` greedy indep set!) |
| [`ChaseSpelling.lean`](../research/lean-bwt/LeanBwt/Observability/ChaseSpelling.lean) | **B6** & **B7** | `spellTape_relabel`, `spellTape_unused_dict`, `spellTape_merge_two`, `spellTape_isCoarsest` | **`rle1_collision_n10_valid`**, **`rle1_collision_n5_unfinished`**, `preRLE1_strictly_finer_than_postRLE1` | `lit1CodeCount_le_flat_len`, `tourCodeBytes_eq_two_mul_of_all_lit` (`81.58%` 2B→1B codes) |
| [`FrontRigidity.lean`](../research/lean-bwt/LeanBwt/Observability/FrontRigidity.lean) | **B1** & **B2** (negative laws) | `bwt_pair_injective`, `bwt_pair_not_coarser`, `column_distinct_separable`, `sorted_col_separable_by_origPtr`, `mtf_list_rigid`, `mtf_state_isCoarsest` | Full active perm `S_q` rigid across MTF cuts; valid BWT pair injective pre-RLE1; every byte of `L` observable | Rules out forgetting MTF state or pre-EOB `L` |

**Note on Settle (B7):** The cut-state monoid (`tag × ℤ²`) and CRC linear shift composition are already proved in `research/synthesis/cut-cocycle-decoder/` and `research/synthesis/in-block-cut-glue-species/`; we reuse them and only prove the pre-RLE1 vs post-RLE1 sharpness witnesses here.

---
## Round 3 — Structural Work Audit & Exact `plan.py` Pricing

Pricing script & raw output: `research/explorations/backward-observability-2026-12-20/price_quotients.py` → `price-quotients-r3.txt` (pin `311fc159b`, `COMPOSITION_OVERLAP_ALPHA = 0.1641`, non-Open `198/431` blocks = `8,895 B` = `0.00424%` unchanged fallback path).

Parent baselines on Wikidata ×4 (`838.80 MB`; 10 GB/s target = `83.88 ms`):
- `10t_par_fused`: `110.04 ms` `plan.py` (`109.08 ms` measured `#3762`; 3% gate `≤ 106.74 ms`)
- `worker-kernel-stack`: `102.47 ms` `plan.py` (`101.13 ms` measured `#3772`; 3% gate `≤ 99.39 ms`)
- `stack + split-flatq + A1`: `94.49 ms` measured `#3786` (3% gate `≤ 91.66 ms`)

| Mechanism (Boundary / Lean Theorem) | Parent | `plan.py` Wall (ms) | `Δ` vs Parent | `GB/s` | `ov` | `cpuΔ` (×4) | Gate Verdict |
|---|---|---:|---:|---:|---:|---:|---|
| `B3-w127` merge `1.18M` w127 splits | `par_fused` | `109.12` | `-0.84%` | `7.69` | `0.00` | `-8.84` | **FAIL** `< 3%` |
| **`B3-fuse` (FREE `pass1=0` ceiling)** | `par_fused` | `97.32` | **`-11.56%`** | `8.62` | `0.00` | `-122.29` | ceiling |
| **`B3-fuse` (paid opt `+0.55 ns/thin`)** | `par_fused` | `100.61` | **`-8.57%`** | `8.34` | `0.00` | `-90.64` | **PASS `≥ 3%`** |
| **`B3-fuse` (paid real `+0.90 ns/thin`)** | `par_fused` | `102.71` | **`-6.66%`** | `8.17` | `0.00` | `-70.50` | **PASS `≥ 3%`** |
| **`B3-fuse` (paid pess `+1.30 ns/thin`)** | `par_fused` | `105.10` | **`-4.49%`** | `7.98` | `0.00` | `-47.48` | **PASS `≥ 3%`** |
| **`STACK + B3-fuse` (paid real `+0.90`)** | `stack` | `96.34` | **`-5.98%`** | `8.71` | `2.69` | `-157.62` | **PASS `≥ 3%`** |
| **`A1(#3786) + B3-fuse` (opt `+0.55`)** | `A1` | `89.20` | **`-5.60%`** | `9.40` | — | `-63.35` | **PASS `≥ 3%`** |
| **`A1(#3786) + B3-fuse` (real `+0.90`)** | `A1` | `90.88` | **`-3.82%`** | `9.23` | — | `-43.21` | **PASS `≥ 3%`** |
| `A1(#3786) + B3-fuse` (pess `+1.30`)** | `A1` | `92.81` | `-1.79%` | `9.04` | — | `-20.19` | FAIL `< 3%` |
| `B4-band-merge` (FREE `17 ns/band`) | `par_fused` | `108.47` | `-1.43%` | `7.73` | `0.00` | `-15.13` | **FAIL** `< 3%` |
| `B4-dead-tape` (FREE `18%` elim ceil) | `par_fused` | `107.87` | `-1.97%` | `7.78` | `0.00` | `-20.87` | **FAIL** `< 3%` |
| `B4-band+dead-tape` (paid merge+DAG) | `par_fused` | `109.75` | `-0.27%` | `7.64` | `0.00` | `-2.81` | **FAIL** `< 3%` |
| `B5-2step -26.81% m` (FREE ceiling) | `par_fused` | `103.13` | `-6.28%` | `8.13` | `1.36` | `-79.44` | ceiling only |
| `B5-2step -26.81% m` (paid `+3.5 ns/row`) | `par_fused` | `112.15` | `+1.92%` | `7.48` | `0.00` | `+20.28` | **FAIL** `< 3%` |
| `B5-2step -26.81% m` (`96 ms` dead-end ctor) | `par_fused` | `111.76` | `+1.57%` | `7.51` | `0.00` | `+16.56` | **FAIL** `< 3%` |
| `B5-F_kept 3B LF_m` (`#3813` Bridge I ceil) | `par_fused` | `107.07` | `-2.70%` | `7.83` | `0.00` | `-28.60` | **FAIL** `< 3%` |
| `B6-lit-bypass` (FREE `0.3 ns/lit` ceil) | `par_fused` | `107.34` | `-2.46%` | `7.81` | `0.00` | `-26.01` | **FAIL** `< 3%` |
| `B6-lit-bypass` (`dead-ends#35` `+10%` A7) | `par_fused` | `112.45` | `+2.19%` | `7.46` | `0.00` | `+23.17` | **FAIL** `< 3%` |

**Structural work audit (what actually disappears vs moves):**
- **B2→B3 (`B3-fuse`):** **ONLY** chain that clears `≥ 3%` paid paper wall across ALL THREE parents (`-6.66%` vs `par_fused`, `-5.98%` vs `stack`, `-3.82%` vs `A1` realistic)! It deletes the `14.39M` thin-run intermediate buffer (`28.77 MB` ×1 / `115.1 MB` ×4 writes + reads) and merges `mtf_rle2` + `pass1` into ONE loop over `huff_syms` emitting `GapProfile` + `FlatQ-u16` directly! Guardrail risk flagged: must check `dead-ends.tsv` row 59 (`mtf-fold` previously passed Wikidata `-7.58%` native but stopped on `text`/`runs` guardrails!) and `SplitMtf` `#3800` (`runs.bz2 +14.59%`).
- **B4 (`band-merge` + `dead-tape`):** Even combined FREE ceiling is `-3.40%`; paid is `-0.27%`. Does NOT clear `≥ 3%` paid (and `dead-ends.tsv` rows 15–16 already killed SLP replacement).
- **B5 (`2-step lit contraction -26.81% m`):** Break-even constructor budget for 3% vs `par_fused` is only **`1.40 ns` per eliminated row** (`39.94 ms` ×4 total), far below known post-A6c edge-chasing constructors (`96 ms` ×4, `dead-ends.tsv` row 28). Only viable if fused directly into BWT/run space during `B2→B3`!
- **B6 (`lit-bypass`):** Free ceiling `< 3%` (`-2.46%`); splitting literal/non-literal branches kills 4-lane MLP (`dead-ends.tsv` row 35).
- **B7 (`Settle`):** `86.19%` clean tiles already fused in `spell_settle`; `0` non-canonical quartets on Wikidata.

**Gate triggered:** Handing back to planning model before designing any `src/` prototype, B5 safety review, or i9 recipe — specifically to examine `B3-fuse` relative to existing `--features mtf-fold` (`dead-ends.tsv` row 59) + `A1` (`#3786`), and to guard `text`/`runs` early refusal!

---

## Round 4 — `B3-fuse` Measurement, `[DERIVED]` Re-Pricing, Forecast Scoring & Climb Limits

Because `B3-fuse` was the sole candidate clearing the `≥ 3%` paid paper gate in Round 3, we measured the existing in-tree implementation (`examples/mtf_fold` with `--features mtf-fold,scan-oracle,ideal-parts,trace,phase-counters` and with `split-flatq`) across all 233 Open Wikidata blocks (`corpora/wikidata.bz2`, zero `src/` edits) before designing any new prototype or i9 recipe.

### 4.1 Code Audit & Interleaved 233-Block Measurement (`b3-ratio-233.txt`)

- **SIMD audit (`src/runs/fold.rs`):** Confirmed `src/runs/fold.rs` already dispatches to `build_bitmaps_avx2_u8` (line 907, called at 997) and `fill_batch_avx2` (line 642, called at 886 and 1061); the gap is not a missing SIMD fallback.
- **Setup:** `bench_b3_ratio.py`, `n=5` interleaved repeats (alternating forward/reverse order after warmup), `--workers 1 --trace --prespin-ms 0`, generic x86-64 release builds in `/tmp/backward-obs-target` and `/tmp/backward-obs-target-sf`. All 20/20 runs matched output SHA-256 `3f075e30..` exactly; both `FS` arms folded `233/233` Open blocks (`0` bailed).

| Arm | Wall (ms) | Worker CPU (ms) | `a5` (ms) | `a6a` (ms) | `fused` (ms) | `A5+A6a` (ms) | `A5+A6a` vs `default_S` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `default_S` | `461.81` | `447.34` | `81.81` | `63.35` | `0.00` | `144.95` | `1.0000×` (`+0.00 ms`) |
| `mtf_fold_FS` | `484.27` | `479.84` | `2.40` | `0.00` | `169.52` | `171.92` | **`1.1860×` (`+26.97 ms` VM)** |
| `split_flatq_S` | `493.23` | `471.34` | `106.49` | `62.32` | `0.00` | `170.48` | `1.1761×` (`+25.53 ms` VM) |
| `split_flatq_FS` | `493.05` | `470.57` | `2.46` | `0.00` | `172.67` | `175.05` | `1.2076×` (`+30.10 ms` VM) |

- `default_S` `A5+A6a` spanned `[141.86..172.44] ms` (4/5 runs in `141.86..146.23 ms`).
- `mtf_fold_FS / split_flatq_S`: `wall = 0.9818×`, `wkr_cpu = 1.0180×`, `A5+A6a = 1.0085×` (`+1.44 ms` VM).
- **Hardware caveat:** These are generic x86-64 VM ratios, not physical i9-10900K measurements. We cross-checked against the i9 JCC-32B residual dissection in `docs/notebook/2026-11-28-a5a6a-residual-dissection.md` (lines 47–48): `P2_mtf = 62.27 ms` (`fill_batch_avx2`), `P2_sink = 73.02 ms` (`FoldSink::batch`: `OutQ16` + `push_strip`), giving `P2_sink / P2_mtf = 1.1726×` → **`[DERIVED]` `P2_sink = 143.97 ms` ×4 (`2.50 ns/thin_run`)**.

### 4.2 `[DERIVED]` Re-Pricing (`price-quotients-r4.txt`)

All figures below are **`[DERIVED]`** projections from VM ratios or the JCC-32B dissection into `plan.py` (never physical i9 measurements). `price-quotients-r3.txt` is preserved untouched as the pre-registered Round 3 record.

| Candidate (Calibration Source) | Parent | `[DERIVED]` Wall (ms) | `Δ` vs Parent | `GB/s` | `ov` | `cpuΔ` (×4) | Gate Verdict |
|---|---|---:|---:|---:|---:|---:|---|
| `R4 B3-fuse` (VM `fold/def = 1.1861×`) | `par_fused` | `114.78` | `+4.31%` | `7.31` | `0.00` | `+45.60` | **FAIL** `< 3%` |
| `R4 B3-fuse` (JCC `P2_sink = 2.50 ns`) | `par_fused` | `112.30` | `+2.05%` | `7.47` | `0.00` | `+21.68` | **FAIL** `< 3%` |
| `R4 STACK + B3-fuse` (JCC `P2_sink = 2.50 ns`) | `stack` | `104.35` | `+1.84%` | `8.04` | `1.12` | `-65.44` | **FAIL** `< 3%` |
| `R4 A1(#3786) + B3-fuse` (VM `fold/sf = 1.0084×`) | `A1` | `94.68` | `+0.19%` | `8.86` | — | `+1.84` | **FAIL** `< 3%` |
| `R4 A1(#3786) + B3-fuse` (JCC `P2_sink = 2.50 ns`) | `A1` | `99.39` | `+5.18%` | `8.44` | — | `+48.97` | **FAIL** `< 3%` |

*(Rounding note: `price-quotients-r4.txt` divides rounded printed medians, giving `1.1861×` and `1.0084×` vs `b3-ratio-233.txt`'s `1.1860×` and `1.0085×`; the difference is `0.01%`, far below the 3% gate.)*

### 4.3 Round 3 Forecast Scoring (Pre-Registered Pin `311fc159b`)

| Round 3 Assumption | Derived `P2_sink` | Forecast Error (ns/thin_run) | Forecast Error (ms CPU ×4) |
|---|---:|---:|---:|
| `opt` (`+0.55 ns/thin_run`) | `+2.50 ns/thin_run` | **MISS `+1.95 ns/thin_run`** | **`+112.32 ms`** |
| `real` (`+0.90 ns/thin_run`) | `+2.50 ns/thin_run` | **MISS `+1.60 ns/thin_run`** | **`+92.18 ms`** |
| `pess` (`+1.30 ns/thin_run`) | `+2.50 ns/thin_run` | **MISS `+1.20 ns/thin_run`** | **`+69.16 ms`** |

Why Round 3 missed: pushing `GapProfile` construction into `mtf_rle2` removes the `14.39M` thin-run buffer (`28.77 MB` ×1), but moves the 256-stream `OutQ16` scatter (`FoldSink::batch`) directly into MTF's inner loop at `~2.50 ns/thin_run` (`143.97 ms` ×4), exceeding the `122.29 ms` ×4 `pass1` cost it eliminates.

### 4.4 Climb Limits & Boundary Summary

- **B3 → B1 upstream push-back:** Blocked mathematically by `FrontRigidity.lean` (`mtf_state_isCoarsest`: full active `S_q` permutation is rigid across every cut) and microarchitecturally by the register-spill wall (`#1010`).
- **B4 (`Induction → Wiring`):** Combined band-merge + dead-tape paid projection is `-0.27%` vs `par_fused` (FREE ceiling `-3.40%`).
- **B5 (`Wiring → Chase`):** `3%` break-even constructor budget for `-26.81% m` contraction is `39.94 ms` ×4 (`1.40 ns` per eliminated row) vs `96 ms` ×4 for the known post-A6c edge-chasing constructor (`dead-ends.tsv` row 28).
- **B6 (`Chase → Spelling`):** Free branchless literal-bypass ceiling is `-2.46%` (`dead-ends.tsv` row 35 records `+10%` misprediction regression when branching on lit vs non-lit).
- **B7 (`Settle`):** `86.19%` clean 8 KiB tiles are already fused in `spell_settle`; `0` non-canonical quartets on Wikidata; RLE1 cut monoid and CRC shift reused from `cut-cocycle-decoder/` and `in-block-cut-glue-species/`.
- **B8 (`Non-Open`):** `198/431` blocks = `8,895 B` (`0.00424%` of output), unchanged fallback path.

### 4.5 Verdict, Parallel Session Check & Handoff

- **Verdict:** On current `master` (`v0.5.33`), **no** proved observability quotient clears the `≥ 3%` paid paper wall gate against its actual parent (`10t_par_fused`, `worker-kernel-stack`, or `A1 #3786`). Accordingly, `src/` is untouched and no i9 recipe is queued.
- **Parallel session check:** `origin/research/decoder-algebra` remains at `6e8d7514b` (`Saturate checked decoder equations and reprice every extraction`). All 6 zero-`sorry`, zero-warning Lean 4 modules under `research/lean-bwt/LeanBwt/Observability/` (`Basic`, `Pass1Induction`, `InductionWiring`, `WiringChase`, `ChaseSpelling`, `FrontRigidity`; `40/40` standard-axiom checks passed) are ready for import by `decoder-algebra` as data-refinement laws and rigidity barriers.
- **Handoff note (`mtf-fold-streaming-admission`):** Any future re-test of `mtf-fold` should benchmark directly against today's `default` (`runs::front_avx2_u8`) and `A1` (`#3786`), and must reduce the `OutQ16` scatter cost inside `FoldSink::batch` below `~2.1 ns/thin_run` before re-entering the `≥ 3%` gate (plus guard `runs.bz2` / `text`).
