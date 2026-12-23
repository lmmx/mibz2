# Mathematical Sourcing for 10 GB/s (20 December 2026)

*Owner direction, 20 December 2026: bring mathematics back into mibz2's speed search, priced strictly through `research/lean-bwt/LeanBwt/Cost.lean` (abstract counts) and `research/cost-map/plan.py` (calibrated i9-10900K machine prices + `COMPOSITION_OVERLAP_ALPHA = 0.1641`). Hold: `explore--mathematical-sourcing-2026-12-20` (session `531ea5136730`). Working branch: `research/mathematical-sourcing-2026-12-20`.*

---

## 0. Setup, Lean Gate, Corpus, and Parent Baselines

- **Lean 4.37.1:** Installed `elan`, ran `lake exe cache get` and `lake build` in `research/lean-bwt/`. **Zero `sorry`**, **zero warnings** (`1,869` jobs). Verified `python3 research/cost-map/lean_verify.py` (**22/22 small-block checks EXACTLY MATCH `LeanBwt.Cost`**).
- **Planner:** `python3 research/cost-map/test_plan.py` passed.
- **Rust:** `rustc 1.99.1 (58cf8f9c3 2026-10-13)`.
- **Corpus:** `corpora/wikidata.bz2` rebuilt from `origin/bench-data` (`windows/wikidata-20261019`), verified SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks: 233 Open = `209,697,662 B`, 198 non-Open = `8,895 B` = `0.00424%`).
- **Peer check (`docs/journal/2026-12-20-atlas-hill-climb.md`):** Checked on `origin/master` and open PRs before Round 1 and Round 2 — not yet published (only live lease `origin/hold/explore--atlas-hill-climb-2026-12-20`). Also reviewed `docs/journal/2026-12-20-astra-overnight.md` so none of Astra's 29 priced proposals are duplicated.

### Parent Baselines (i9-10900K, Wikidata ×4 = `838,800,784 B`; 10 GB/s target = `83.88 ms`)

| Parent | Path | Measured i9 Wall | Throughput | `plan.py` Raw |
|---|---|---:|---:|---:|
| Default `1t` | `mibz2::decode` | `1120.16 ms` | `0.75 GB/s` | `1120.16 ms` |
| Default `10t_stream` | `BzReader::parallel(10)` | `149.16 ms` | `5.62 GB/s` | `149.16 ms` |
| Fresh-buffer `10t_direct` | `decode_parallel(10)` | `193.56 ms` | `4.33 GB/s` | `193.56 ms` |
| Default `10t_par_fused` (`#3762` / `#3801`) | parallel scan + L1 fused settle | **`109.08 ms`** D (`109.46 ms` J) | `7.69 GB/s` | `110.04 ms` |
| Opt-in `worker-kernel-stack` (`#3772`) | `V6b + P6 + r7a + r7b` | **`101.13 ms`** D (`102.13 ms` J) | `8.29 GB/s` | `100.98 ms` |
| Opt-in `stack + split-flatq` (`#3780`) | + `SplitMtf + FlatQ-u16` | `98.61 ms` D (`99.30 ms` J) | `8.51 GB/s` | `95.79 ms` |
| Opt-in `A1 retained ranks` (`#3786`) | + `RankGaps` constructor | `94.49 ms` D (`94.98 ms` J) | `8.88 GB/s` | `92.24 ms` |

Every forecast below names its exact parent baseline and states non-Open behavior (`198/431` blocks, `0.00424%` bytes, unchanged fallback path).

---

## Checkpoint 1 — First Bridge: Nested Referenced First-Return Induction

**Question:** Can nested first-return induction (`B₂ ⊆ B₁`) carry **references** into level-1 return words (`RefWord ι₁ := List ι₁`) instead of expanding them into a second byte dictionary, and beat today's Open whole-bill?

### 1.1 Exact Reference Algebra (Lean 4, zero `sorry`)

Formalized in [`research/lean-bwt/LeanBwt/NestedRef.lean`](../../research/lean-bwt/LeanBwt/NestedRef.lean) (exported from `LeanBwt.lean`; `lake build` clean, 0 warnings, 0 `sorry`; verified by `nested_ref_verify.py` 5/5 Python checks + `LEAN_NESTEDREF_RUNTIME_OK`):

- `RefWord (ι₁ : Type*) := List ι₁`, `expandRef dict₁ r := r.flatMap dict₁`.
- `expandRef_append`: `expandRef dict₁ (r₁ ++ r₂) = expandRef dict₁ r₁ ++ expandRef dict₁ r₂` (monoid homomorphism).
- `nested_returnWord_exact`: for any `B₂ ⊆ B₁ ⊆ β` and `tok₁ : B₁ → ι₁` with `dict₁ (tok₁ y) = returnWord π L B₁ y`, the direct level-2 return word equals `expandRef dict₁` of the level-2 reference word over `firstReturn π B₁`.
- `refWordIET_step_expand` & `refWordIET_step_wordAt_expand`: running `WordIET.step` directly on `WordIET ι₁ ι₂` (token references, **no byte copy during level-2 elimination**) commutes identically with `expandIET dict₁`.
- **`nestedRef_chases_eq_m1` (Reference-Chasing Conservation Law):** On any single-cycle level-1 map `π₁` on `B₁` (all `233/233` Open Wikidata blocks are single-cycle!) and any non-empty `B₂ ⊆ B₁`:
  $$\sum_{x \in B_2} |r_2(x)| = |B_1|.$$
  **Economic corollary:** Even without expanding bytes, nested referenced induction eliminates only `|B₁| - |B₂|` random hops on `links`. It **conserves** all `|B₁|` level-1 reference dereferences AND all `|B₁|` indirect `dict₁[tok₁]` lookups during emission.

Smallest exact non-expanding reference forms compared:
1. **`Ref-Inline` (`u16` token tape + inline-8 handle):** `max_fbucket_m = 31,256` (`0/233` blocks exceed `65,536`), so `u16` token IDs fit on 233/233 blocks. Pack up to 8 `u16` tokens in a 16 B slot; overflow to a flat `u16` tape.
2. **`Ref-Tree` (wavefront parent chain):** `(parent_node, tok₁_id)` (8 B/node). Avoids copying, but adds a dependent parent-pointer chase per dereferenced token (`|B₁|` random L2 hops).

### 1.2 Whole-Bill `plan.py` Pricing (Parent: `10t_par_fused`, `110.04 ms` / `109.08 ms` measured)

Exact counts: Chain 1 from `real-block-induction-census` (116 held-out blocks scaled ×`2.0086` to 233 Open blocks); Chain 2 from our safe-Rust 233-block census harness `research/explorations/mathematical-sourcing-2026-12-20/census-233.txt` (`nestedRef_chases_eq_m1` verified `233/233` exact: `sum_refs == 26,567,581`).

**Chain 1: `L → B1 (fixed:GF:1:4) → B2 (")` (`|B1| = 51.20M`, `|B2| = 31.47M`, `V₂ = 3.55M`):**

| Scenario | `C₁` (×4 ms) | `C₂` (×4 ms) | Chase+Ref (×4 ms) | Emit (×4 ms) | Wall (ms) | vs `10t_par_fused` |
|---|---:|---:|---:|---:|---:|---:|
| Open baseline (`L=16`) | `359.4` | `0.0` | `147.7` | `176.1` | **`110.04`** | `1.000×` |
| Chain 1 `Ref-Inline` (optimistic wf) | `422.3` | `133.5` | `81.2` | `106.5` | `116.31` | `1.057×` (STOP) |
| Chain 1 `Ref-Inline` (scaled W2 + L2 `dict₁`) | `709.3` | `133.5` | `81.2` | `239.6` | `160.00` | `1.454×` (STOP) |
| Chain 1 `Ref-Tree` (parent chain) | `422.3` | `133.5` | `281.9` | `239.6` | `151.03` | `1.372×` (STOP) |
| Chain 1 FREE `C₁+C₂` ceiling (consumer only) | `0.0` | `0.0` | `81.2` | `106.5` | `66.96` | `0.609×` |

*Where Chain 1 breaks:* Even with zero byte expansion, **level-1 + level-2 construction (`422.3 + 133.5 = 555.8 ms` ×4 optimistic) alone exceeds Open's entire constructor (`359.4 ms`) by `1.55×`**, and `dict₁` (`13.3k` groups/blk ≈ `90 KiB/blk`) spills L1d.

**Chain 2: `L → Open(LIMIT=16) → B2` (exact 233-block census, `m₁ = 26,567,581`):**

| `B₂` subset | `m₂` (`% m₁`) | `inl8` fits | Distinct ref words | Distinct ref toks (dedup) | Chase (ms ×4) | `ref_read` (ms ×4) | `L2_ctor` budget | Min paid `C₂` | Free-`L2` wall | Min-paid wall | Real `C₂` wall |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `quote (")` | `2.69M` (`10.1%`) | `74.0%` | `731.5k` | `17.21M` (`1.54×`) | `14.3` | `26.6` | `106.9` | `169.7` | `100.75 ms` | `116.58 ms` | `149.32 ms` |
| `top-1 F` | `2.69M` (`10.1%`) | `74.0%` | `733.2k` | `17.21M` (`1.54×`) | `14.3` | `26.6` | `106.9` | `169.7` | `100.75 ms` | `116.58 ms` | `149.36 ms` |
| `top-4 F` | `6.81M` (`25.7%`) | `89.9%` | `1.79M` | `13.35M` (`1.99×`) | `36.2` | `26.6` | `84.9` | `167.4` | `102.66 ms` | `118.62 ms` | `180.11 ms` |
| `top-16 F` | `18.89M` (`71.1%`) | `99.7%` | `745.7k` | `2.60M` (`10.21×`) | `105.0` | `26.6` | `16.2` | `161.0` | `108.64 ms` | `125.10 ms` | `159.14 ms` |

*Where Chain 2 breaks:* **STOP.** Conserved `dict₁` emission (`176.1 ms`) + conserved `ref_read` (`26.6–55.3 ms` for `m₁ = 26.57M` `u16` tokens) leaves at most **`106.9 ms` ×4 CPU** for `L2` construction even when `|B₂|` is cut by `90%` (`quote (")`). Yet `distinct_ref_toks` is `17.21M` (`1.54×` dedup only — almost no sharing), so even a bare minimum `L2` pass (`1.50 ns/row × m₁ + 0.15 ns/tok`) costs **`169.7 ms` ×4 (`1.59×` over budget)**, and hash-interning `731.5k` distinct ref words costs **`455.9 ms` ×4 (`4.26×` over budget)**. **Non-expanding reference nesting does NOT rescue nested first-return induction.**

*(Parent comparison note: vs `worker-kernel-stack` `101.13 ms`, even free-`L2` Chain 2 saves `< 8.7 ms` and cannot fit `C₂`.)*

---

## Checkpoint 2 — Round 1: Broad Mathematical Bridges Pass

Filter: `docs/journal/2026-11-22-classical-tools-audit.md` (**load-bearing** vs **relabel/decorative/dead-end**). Every framework from `docs/journal/2026-11-20-kitchen-sink.md` (18), proved synthesis/species results (5), and new candidates (3):

| # | Framework | Verdict | One-line Cost-Model / Audit Reason |
|---:|---|---|---|
| 1 | Rauzy fractals & Pisot conjecture | Drop | Decorative/inapplicable: Wikidata has `53.6–67.1%` 122-bit GUID entropy and `σ_route = 4,255/blk` (not a Pisot substitution); changes 0 counts/prices. |
| 2 | Veech groups & `SL(2,ℤ)` on origamis | Drop (STOP) | Proved obstruction: horizontal shear `T^k` preserves cyclic runs identically (`LeanBwt.MathBridges.cyclicBreaks_shift`); vertical shear `Ψ^k` explodes intervals (`runs-and-psi-k-233.tsv`, `18.5–29.6M`). |
| 3 | Krohn–Rhodes & semigroup scans | Drop | Relabel / already shipped: `MTF` already separates `S_256` permutation from `RUNA/RUNB` counter; RLE1+CRC fusion already shipped in `spell_settle`; cross-Huffman fusion stopped (`dead-ends.tsv`, Astra H1/H2). |
| 4 | Dimension groups & `K_0` of AF algebras | Drop | Decorative/relabel: computing `K_0` requires building the hierarchy it classifies; per-block tuning oracle caps `< 1%` (`cost-planner.md` §4). |
| 5 | Numeration systems (Ostrowski / Dumont–Thomas) | Drop | Synthetic-only: `0.00%` RV steps have `q ≥ 2` on Wikidata (`classical-tools-audit.md` row 25). |
| 6 | Random permutation stats (Poisson–Dirichlet / Whitworth) | Model only | Explains GUID wall & 8-lane balance (`H_k/k`, `eff_K`); changes no stage count or price. |
| 7 | **Learned indexes (PGM-index)** | **SURVIVES (Bridge G)** | **Surprise on 233 blocks:** `des(Ψ_m) = 211,711` (**`0.80%` of `m`**, mean increasing run `125.5` rows!), though `14.35M` translation pieces (`53.2%` gaps `> 1`) bar pure linear PGM without residuals. Feeds Bridge A's monotone block-base `u16` encoding! |
| 8 | RSK correspondence | Drop | Decorative / dominated: `LDS(T) > σ` on `112/117` Wikidata blocks (`dead-ends.tsv` row 23); `O(m log m)` build > Open's chase. |
| 9 | Coxeter groups (reduced words / Bruhat) | Drop | Relabel / killed: prefix-rotations tested in Astra M2 (`0.14 ms` ceiling vs `0.68 ms` cost) and `hot-loop-chain-mtf-front V3/V3b` (STOP). |
| 10 | Cluster algebras & snake graphs | Drop | Decorative on real data: spiral contraction triggers on `0/431` Wikidata blocks (`classical-tools-audit.md` row 4). |
| 11 | Christoffel words & Markoff numbers | Drop | Falsified: `90–95%` runs fail constant modular shift (`classical-tools-audit.md` row 10). |
| 12 | Braids & knot theory | Drop | Decorative: braid closure of `(LF, +1)` alters no count or price. |
| 13 | Tropical geometry (min-plus) | Drop | Analogy / killed as Zorich `Z`: piecewise-linear subtraction linear only inside a single strict batch; `Z` lost `1.255× B` (`#3696`). |
| 14 | Additive combinatorics & discrepancy | Drop | Falsified: `ET(G_w1) ≈ 0` refuted (`classical-tools-audit.md` row 23). |
| 15 | Free probability & random matrices | Drop | Decorative: thin-row matrix spectrum changes no count or price. |
| 16 | **Optimal transport (`LF` monotone map)** | **SURVIVES (Bridge A)** | `F (lf x) = L x` (`LeanBwt.MathBridges.literal_returnWord_eq_F`, verified `26,567,581/26,567,581` = `100%`) eliminates byte payload on all `81.58%` 1-byte literal rows, targeting `edges` shrinking `4.00 B → 2.00–2.25 B` (**L2 miss: `32.04% → 7.19–9.28%`!**). |
| 17 | Category theory & operads | Drop | Relabel / ceiling `< 0.85%`: intra-block parallel emission caps `≤ 0.71 ms` on 10T (`in-block-cut-glue-species`). |
| 18 | Compressed sensing | Drop | Inapplicable: nonlinear permutation with full observation; `53.6–67.1%` 122-bit GUID entropy incompressible. |
| 19 | `in-block-cut-glue-species` | Drop (10T) | Proved exact, but destination-cell ceiling `Δ ≤ 0.71 ms` (`0.85%` of `83.88 ms`). |
| 20 | **`fibre-prefix-composition-law` (`N←` vs `N→`)** | **SURVIVES (Bridge H)** | First real-data `N←` measurement (16 Open blocks, `"`): **`N← / N→ = 0.5780` (`-42.2%` fewer nodes!)** with `248` merges/blk. Priced in Round 2. |
| 21 | `cut-cocycle-decoder` (RLE1 `tag × ℤ²`) | Drop (10T) | RLE1 already fused in L1-hot `spell_settle`; moving origin stopped on i9 (`2026-12-07-rle1-output-origin-result.md`). |
| 22 | `RankGaps` (retained-rank cancellation) | Already shipped | **KEEP** in `#3786` (`A1`, **`94.49 ms`**, `8.88 GB/s`) — strongest parent baseline. |
| 23 | `NestedRef` (derived-BWT `uv < vu` referencing) | First Bridge (STOP) | Proved exact in `LeanBwt/NestedRef.lean`, killed by `nestedRef_chases_eq_m1` + `C₂` budget (Checkpoint 1). |
| 24 | *New (Bridge F)*: `LONG`-word unique dedup & tiering | Drop (already shipped) | Census found `unique_long = 275.9/blk` (`28.7 KiB/blk`, `24.88×` reuse!), **but** `src/open/endpoint/out_scratch_flat.rs` already dedups surviving `LONG` words into compact `self.spelling` and `PB6` handles `16..=64 B` branchlessly. |
| 25 | *New (Bridge I)*: Backward `LF_m` `15-bit` `F`-bucket offset | **SURVIVES (Bridge I)** | Census found **`max_fbucket_m = 31,256` (`0/233 > 65,536`)**: every `LF_m` target fits in **`15 bits`** relative to `C_kept[L[p]]` (1 KiB L1d), pairing with `L[p]` (`8 bits`) in `23 bits` (`3 B/row`). |

**Surviving bridges entering Round 2:** **Bridge A** (Optimal-Transport `F_kept` literal factoring + packed `edges`), **Bridge G** (PGM / monotone `Ψ_m` `base[p>>6] + u16`), **Bridge H** (dual-filtration arrival wavefront `N←`), and **Bridge I** (backward `LF_m` 15-bit `F`-bucket offset).

---

## Checkpoint 3 — Round 2: Lean Proofs, 233-Block Census, and Pre-Registered `plan.py` Forecasts

### 3.1 Lean Formalization (`research/lean-bwt/LeanBwt/MathBridges.lean`, zero `sorry`, zero warnings)

- `FCol`, `lf_preserves_F`, `literal_returnWord_eq_F`, `first_emitted_byte_eq_F`, `returnWord_head_eq_F` (Bridge A).
- `descents`, `transBreaks`, `transPieces`, `descents_le_transBreaks`, `descents_add_one_le_transPieces`, `transPieces_le_length` (Bridge G).
- `cyclicBreaks`, `cyclicShift`, `cyclicBreaks_shift` (`SL(2,ℤ)` horizontal shear obstruction).
- `EdgeClass`, `classifyWordLen`, `countEdgeClasses_sum`, `countEdgeClasses_long_eq`, `packedEdgeBytes_mono_bits`.
- Verified via `lake build` (`1,869` jobs, 0 errors, 0 warnings, 0 `sorry`) and `LEAN_MATHBRIDGES_RUNTIME_OK`.

### 3.2 Key 233-Block Census Findings (`census-233.txt`, exact safe Rust)

- `open_n = 209,697,662`, `open_m = 26,567,581` (`12.67%`): `lit1 = 21,672,913` (`81.58%`), `inl2_16 = 3,186,535` (`11.99%`), `long = 1,708,133` (`6.43%`).
- `F_kept[k] == L[psi(r)]` verified **`26,567,581 / 26,567,581` (`100.00%`)**.
- `bits17_blks = 187/233`, `bits18_blks = 46/233`, `max_fbucket_m = 31,256` (`0/233 > 65,536`).
- `psi_m_pieces = 14,353,190` (`1.85 rows/piece`), **`des(Psi_m) = 211,711` (`0.80%` of `m`!)**, `des(LF_m) = 7,176,377` (`27.01%`).
- 8-lane i9 cache sim (32 KiB 8W L1d, 256 KiB 4W L2):
  - `4.00 B` (prod `edges`): `L1 = 87.05%`, `L2 = 32.04%` (`8.51M` misses)
  - `2.50 B` (20-bit): `L1 = 81.39%`, `L2 = 11.71%` (`3.11M`, `-63.4%` L2)
  - `2.25 B` (18-bit): `L1 = 79.83%`, `L2 = 9.28%` (`2.46M`, `-71.0%` L2)
  - `2.00 B` (16-bit LB): `L1 = 77.94%`, `L2 = 7.19%` (`1.91M`, `-77.6%` L2)
- `LONG` length histogram: `17..32 B` = `466k` (`4.94% B`), `33..64 B` = `580k` (`13.29% B`), `65..128 B` = `263k` (`11.41% B`), `>128 B` = `399k` (`51.65% B`). `unique_long = 64,278` (`275.9/blk`, `28.7 KiB/blk`, `24.88×` reuse).
- `N→` vs `N←` (16 Open blocks, `"`): `N→ = 2,161,135` (`135,071/blk`), `N← = 1,249,150` (`78,072/blk`), **`N← / N→ = 0.5780`**, `arr_merges_needed = 3,965` (`248/blk`).

### 3.3 Pre-Registered `plan.py` Forecasts (Parent: `10t_par_fused`, `110.04 ms` / `109.08 ms` measured)

| Bridge | `plan.py` Wall (ms) | `Δ` vs `10t_par_fused` | `GB/s` | `chase` Δ CPU (×4) | Extra CPU (×4) | Counter Prediction | Verdict |
|---|---:|---:|---:|---:|---:|---|---|
| `Bridge A-2.50B` (FREE ceiling) | `105.45` | `-4.17%` | `7.95` | `-44.15 ms` | `0.00` | `L2` `-63.4%` (`8.51→3.11M`) | ceiling only |
| `Bridge A-2.25B` (FREE ceiling) | `104.86` | `-4.71%` | `8.00` | `-49.82 ms` | `0.00` | `L2` `-71.0%` (`8.51→2.46M`) | ceiling only |
| `Bridge A-2.00B` (FREE ceiling) | `104.33` | `-5.19%` | `8.04` | `-54.94 ms` | `0.00` | `L2` `-77.6%` (`8.51→1.91M`) | ceiling only |
| `Bridge A-2.25B` (paid bitmap+pack) | `119.31` | `+8.42%` | `7.03` | `-49.82 ms` | `+138.92` | `L2` `-71.0%`, `Ir` `+` | **STOP** |
| `Bridge A-2.00B` (`base+u16`, opt) | `113.17` | `+2.84%` | `7.41` | `-54.94 ms` | `+85.02` | `L2` `-77.6%`, `L1` bitmap `+` | **STOP** |
| `Bridge A-2.00B` (ultra-opt `+0.25 ns`) | `107.09` | `-2.68%` | `7.83` | `-54.94 ms` | `+26.57` | `L2` `-77.6%`, `< 3%` gate | `< 3%` (micro-price next!) |
| `Stack + A-2.00B` (FREE ceiling) | `98.65` | `-3.73%` vs stack `102.47` | `8.50` | `-73.50 ms` | `-57.57` | `L2` `-77.6%`, ov=`2.24 ms` | ceiling only |
| `Stack + A-2.00B` (opt `+0.50 ns`) | `103.27` | `+0.78%` vs stack `102.47` | `8.12` | `-73.50 ms` | `-4.44` | `L2` `-77.6%`, ov=`1.33 ms` | **STOP** |
| `Bridge G` (`3B u16 Psi + u8/esc`) | `109.82` | `-0.20%` | `7.64` | — | — | `L2` `-41.3%` (`32→18.8%`) | **STOP** |
| `Bridge H` (`N←` `0.578×` nodes) | `127.32` | `+15.70%` | `6.59` | — | `+166.2` | `nodes` `-42.2%`, `merges` `+248/b` | **STOP** |
| `REF: worker-kernel-stack` (`#3772`) | `102.47` | `-6.88%` | `8.19` | — | — | ov=`1.49 ms` | baseline ref |

*(3% gate vs `10t_par_fused` `110.04 ms` is `≤ 106.74 ms`; vs `worker-kernel-stack` `101.13 ms` is `≤ 98.10 ms`. Before closing Bridge A-2.00B, we measure the exact isolated micro-kernel primitive price of `base[p>>6] + u16` + `L1d is_nonlit bitmap` vs `4B u32` `edges` on all 233 Open blocks to score the forecast above!)*

---

## Checkpoint 4 — Round 2 Closeout: Micro-Kernel Primitive Pricing, Forecast Scoring, and Bridge I

*Artifact:* `research/explorations/mathematical-sourcing-2026-12-20/micro-bench-233.txt` (exact `#![forbid(unsafe_code)]`, 5 interleaved rounds, exact non-overlapping 8-lane arcs summing to `m = 26,567,581`, checksum verified `4B == disj == M1-K6 == M1-K5 == 3B_LF_m == M3_split == 4188694556`, zero compiler warnings).
*Peer re-check before Round 3:* `git fetch origin` confirmed `origin/master` moved only by `cc1d8a6ef` (owner direction `#3809`); `docs/journal/2026-12-20-atlas-hill-climb.md` still not on `origin/master`, and open PRs `#3811` (shared cost-map model) / `#3812` (retained-rank worker-stack port) do not overlap our bridges.

### 4.1 Smart Monotone Chunk Base & 233-Block Geometry (`micro-bench-233.txt`)

Picking `base[ci]` as the start of the larger monotone segment inside each chunk (instead of naive `min`) cuts `0xFFFF` escape rates roughly in half across all 233 Open blocks:

| Chunk (`2^K`) | Chunks (`16B` hdr KiB/b) | `exc_min` | `exc_smart` | `mixed_F` | `B/row` (`d+b+e`) | `B/row` (`hdr16`) |
|---|---:|---:|---:|---:|---:|---:|
| `32` (`K=5`) | `830,348` (`55.68`) | `4.09%` | `673,942` (`2.54%`) | `2.0%` | `2.226` | `2.602` |
| `64` (`K=6`) | `415,235` (`27.85`) | `6.61%` | `971,787` (`3.66%`) | `3.6%` | `2.209` | `2.396` |
| `128` (`K=7`) | `207,676` (`13.93`) | `10.27%` | `1,315,353` (`4.95%`) | `6.6%` | `2.229` | `2.323` |
| `256` (`K=8`) | `103,894` (`6.97`) | `15.17%` | `1,763,701` (`6.64%`) | `11.8%` | `2.281` | `2.328` |

Intrinsic per-block routing split (`M2`): `m ≤ 131,072` (`17-bit`): **`187/233` blocks (`70.23%` of `m`)**; `18-bit`: **`46/233` blocks (`29.77%` of `m`)**.

### 4.2 Exact 8-Lane Cache Simulation & Interleaved Micro-Kernel Timings

Calibrated i9 anchor (`i9-prices.json`): `4B` chase `1.2512 ns/row` (`1t`), **`1.3903 ns/row` (`10t_stream`)**. VM baseline `4B` chase: `90.73 ms` (`3.415 ns/row`, **`i9/VM = 0.407×` for `10t`**). Container timings flag dependency/instruction overhead only; i9 cache savings come strictly from `plan.py`'s calibrated L1/L2 model.

| Variant | i9 Sim `L1_miss` | i9 Sim `L2_miss` | VM Med (ms) | `ns/r` (`×4B`) | `Δ_vm` (`ns/r`) | `Δ_scaled` (`ms ×4`) |
|---|---:|---:|---:|---:|---:|---:|
| `1. 4B edges (baseline)` | `87.05%` | `32.04%` | `90.73` | `3.415` (`1.000×`) | `+0.000` | `+0.00` |
| `2. 2B base+u16 only` | — | — | `109.19` | `4.110` (`1.204×`) | `+0.695` | **`+30.07`** |
| `3. 2B disjoint (d+b+nl+cf)` | `132.95%` | `10.23%` | `257.71` | `9.700` (`2.841×`) | `+6.285` | **`+271.93`** |
| `4. M1 K=6 delta+hdr16 (fused)` | `131.27%` | `11.08%` | `194.78` | `7.331` (`2.147×`) | `+3.916` | **`+169.44`** |
| `5. M1 K=5 delta+hdr16 (fused)` | `153.31%` | `16.56%` | `167.13` | `6.291` (`1.842×`) | `+2.876` | **`+124.42`** |
| `6. 3B fwd Psi_m (slice 1 chk)` | `83.82%` | `18.76%` | `83.43` | `3.140` (`0.920×`) | `-0.275` | **`-11.88`** |
| `7. 3B bwd LF_m (Bridge I slc)` | `83.82%` | `18.76%` | `100.96` | `3.800` (`1.113×`) | `+0.385` | **`+16.67`** |
| `8. M3 split 1B+2B LF_m` | `167.26%` | `32.81%` | `79.79` | `3.003` (`0.879×`) | `-0.412` | **`-17.81`** |

*Codegen trap caught via `objdump`:* Initial `[buf[o], buf[o+1], buf[o+2], buf[o+3]]` emitted 4 separate bounds checks per lane (32 branches/step, spilling registers: `155.62 ms = 1.447×` for `3B fwd`, `166.77 ms = 1.551×` for `3B bwd`). Switching to `buf[o..o+4].try_into().unwrap()` cut `3B fwd` from `155.62 → 83.43 ms` (`0.920×`!) and `3B bwd` from `166.77 → 100.96 ms` (`1.113×`).

*Container-cache trap caught on `M3`:* `M3 split 1B+2B LF_m` looked fastest on the VM (`79.79 ms`, `0.879×`) because two aligned loads avoid `3*r` and `c_kept[b1]` latency on a large VM cache — **but** on the calibrated i9 `32 KiB L1d / 256 KiB L2` simulator, two full-length arrays push `L1_miss` to `167.26%` and `L2_miss` to `32.81%` (**worse than `4B edges` `32.04%`!**).

### 4.3 Scoring Round 2 Measurements Against Pre-Registered Checkpoint 3 Forecasts

| Pre-Registered Forecast (Checkpoint 3) | Forecast (`plan.py`) | Measured-Anchored (`plan.py`) | Error (Miss) & Cause |
|---|---:|---:|---|
| `Bridge A-2.00B (ultra-opt +0.25 ns/r)` | `107.09 ms` | `107.45 ms` (`base+u16` only!) | `+0.36 ms` — even **without** `nl_bits` or `F_kept`, `base+u16` costs `+0.283 ns/r` scaled (`+30.07 ms` ×4), leaving `< 3%`! |
| `Bridge A-2.00B (base+u16, opt +0.80 ns/r)` | `113.17 ms` | `132.61 ms` (disjoint full) | **`+19.44 ms` MISS** — underestimated 4 disjoint loads (`L1_miss=132.95%`) + `3.6%` `mixed_F` + `3.66%` `exc_smart` branch penalties! |
| `Bridge A-2.25B (paid: L1 bitmap+pack)` | `119.31 ms` | (dominated by `M1` `125.8–127.3 ms`) | Directionally correct STOP (`+8.42%` predicted vs `+14–16%` measured-anchored). |

---

## Checkpoint 5 — Round 3: Mutations M1–M4, Bridge I Lean Proof, ≥3% Gate Verdicts, and Synthesis

*Pricing script output:* `research/explorations/mathematical-sourcing-2026-12-20/price-bridges-r2-r3.txt` (parent baselines: `10t_par_fused` `110.04 ms` `plan.py` / `109.08 ms` measured, 3% gate **`≤ 106.74 ms`**; `worker-kernel-stack` `102.47 ms` `plan.py` / `101.13 ms` measured, 3% gate **`≤ 99.39 ms` / `≤ 98.10 ms`**; non-Open `198/431` blocks = `8,895 B` = `0.00424%` unchanged fallback path).

### 5.1 Bridge I Lean 4 Formalization (zero `sorry`, zero warnings)

Added to [`research/lean-bwt/LeanBwt/MathBridges.lean`](../../research/lean-bwt/LeanBwt/MathBridges.lean) and verified by `lake build` (`1,869` jobs, 0 errors, 0 warnings, 0 `sorry`) + `verify_bridges.py` (`LEAN_MATHBRIDGES_RUNTIME_OK`):
- `monotone_FCol`: `Monotone (FCol L)`.
- `bucketCount`, `bucketStart`, `bucketOffset`, `bucketOffset_lt_bucketCount`.
- `bucketStart_add_bucketOffset`: for any `Monotone F`, `bucketStart F (F x) + bucketOffset F x = x.val`.
- `bucketOffset_lt_pow15` & `bridgeI_lfm_exact`: if `∀ c, bucketCount F c < 32768` (verified on `233/233` Open blocks; max `31,256`), then `(is_nonlit, F x, bucketOffset F x)` packs losslessly into `1 + 8 + 15 = 24 bits` (`3 B/row`) and reconstructs `x` exactly via `C_kept[b1] + off15`.

### 5.2 Complete Round 2 & Round 3 `plan.py` Table (Strict ≥3% Paid Gate)

| Bridge / Mutation | Parent | `plan.py` Wall (ms) | `Δ` | `GB/s` | `ov` (ms) | `chase Δ` (×4) | Extra (×4) | Verdict |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `Bridge A-2.00B` (FREE ceiling) | `par_fused` | `104.33` | `-5.19%` | `8.04` | `0.00` | `-54.94` | `0.00` | ceiling only |
| `Bridge A-2.00B` (`base+u16` ONLY) | `par_fused` | `107.45` | `-2.35%` | `7.81` | `0.00` | `-54.94` | `+30.07` | **STOP** (`< 3%`, missing `nl`/`F`) |
| `Bridge A-2.00B` (disjoint `d+b+nl+cf`) | `par_fused` | `132.61` | `+20.51%` | `6.33` | `0.00` | `-54.94` | `+271.93` | **STOP** |
| `Bridge I: 3B LF_m` (FREE ceiling) | `par_fused` | `107.07` | `-2.70%` | `7.83` | `0.00` | `-28.60` | `0.00` | **STOP** (ceiling `< 3%`!) |
| `Bridge I: 3B LF_m` (unpack+nonlit) | `par_fused` | `109.51` | `-0.48%` | `7.66` | `0.00` | `-28.60` | `+23.52` | **STOP** |
| `Bridge I: 3B LF_m` (full `+wire+rev`) | `par_fused` | `113.38` | `+3.03%` | `7.40` | `0.00` | `-28.60` | `+60.71` | **STOP** |
| `Bridge A-3B fwd Psi_m` (`+nl+chunkF`) | `par_fused` | `112.20` | `+1.96%` | `7.48` | `0.00` | `-28.60` | `+49.36` | **STOP** |
| `M1 K=6 hdr16` (FREE cache ceiling) | `par_fused` | `109.01` | `-0.94%` | `7.70` | `0.00` | `-9.95` | `0.00` | **STOP** (`L1=131.3%`) |
| `M1 K=6 hdr16` (paid: micro+nonlit) | `par_fused` | `127.34` | `+15.72%` | `6.59` | `0.00` | `-9.95` | `+176.29` | **STOP** |
| `M1 K=5 hdr16` (FREE cache ceiling) | `par_fused` | `112.19` | `+1.95%` | `7.48` | `0.00` | `+20.63` | `0.00` | **STOP** (`L1=153.3%`) |
| `M1 K=5 hdr16` (paid: micro+nonlit) | `par_fused` | `125.84` | `+14.36%` | `6.67` | `0.00` | `+20.63` | `+131.27` | **STOP** |
| `M2 17b/18b routed` (FREE ceiling) | `par_fused` | `104.67` | `-4.88%` | `8.01` | `0.00` | `-51.62` | `0.00` | ceiling only |
| `M2 17b/18b routed` (paid `+0.50 ns/r`) | `par_fused` | `110.20` | `+0.14%` | `7.61` | `0.00` | `-51.62` | `+53.14` | **STOP** |
| `M3 split 1B+2B LF_m` (FREE i9 cache) | `par_fused` | `116.93` | `+6.26%` | `7.17` | `0.00` | `+66.25` | `0.00` | **STOP** (`L2=32.8% > 32.0%`) |
| `M3 split 1B+2B LF_m` (`+nl+rev`) | `par_fused` | `119.85` | `+8.92%` | `7.00` | `0.00` | `+66.25` | `+28.10` | **STOP** |
| `Stack + Bridge I 3B` (FREE ceiling) | `stack` | `100.48` | `-1.94%` | `8.35` | `1.88` | `-52.43` | `-57.57` | **STOP** (ceiling `< 3%`) |
| `Stack + Bridge I 3B` (paid+nonlit) | `stack` | `102.52` | `+0.05%` | `8.18` | `1.48` | `-52.43` | `-34.05` | **STOP** |
| `Stack + Bridge A-2.00B` (`+base` ONLY) | `stack` | `101.26` | `-1.18%` | `8.28` | `1.72` | `-73.50` | `-27.50` | **STOP** |
| `Stack + M1 K=6 hdr16` (FREE cache) | `stack` | `101.77` | `-0.68%` | `8.24` | `1.62` | `-37.51` | `-57.57` | **STOP** |
| `Stack + M2 17b/18b` (paid `+0.50 ns/r`) | `stack` | `103.50` | `+1.00%` | `8.10` | `1.28` | `-70.84` | `-4.44` | **STOP** |

*(Mutation M4 check: `K=7` `exc_smart=4.95%`, `mixed_F=6.6%`, `2.323 B/r` and `K=8` `exc_smart=6.64%`, `mixed_F=11.8%`, `2.328 B/r` remain 2-load layouts dominated by `K=6`/`K=5` on exception and mixed-F branch rates; `Ψ^k` higher powers remain dead per `dead-ends.tsv`.)*

### 5.3 Final Synthesis — Which Work Disappears, and Which Merely Moves?

**No paid mathematical bridge or mutation cleared the ≥3% paper gate**, so no `src/` edit or i9 recipe is queued. Every proved identity remains in Lean 4 (`NestedRef.lean`, `MathBridges.lean`, zero `sorry`) to license future ideas.

1. **`NestedRef` (First Bridge — STOP):** Eliminates `|B₁| - |B₂|` random hops, **conserves** all `|B₁|` ref dereferences and `dict₁` lookups (`nestedRef_chases_eq_m1`). Work moves into `C₂` (`169.7–455.9 ms` ×4 vs `106.9 ms` budget).
2. **`Bridge A` (`F_kept` literal factoring — STOP):** Cuts `edges` payload on `81.58%` of rows (`L2 -77.6%`, `-54.94 ms` ×4 ceiling), **but** the removed bits (`is_nonlit`, `F_kept`, `base`, `exc`) move into extra L1d loads (`131–133%` misses/row) and `2–3.7%` rare branches (`+30.1` to `+271.9 ms` ×4).
3. **`Bridge I` (`LF_m` `15-bit` `F`-bucket offset — STOP):** Eliminates `F`-bucket lookup in a single `3B` load (`bridgeI_lfm_exact`), **but** L2 drops only to `18.76%` (`-28.60 ms` ×4 = `-2.70%` ceiling, already `< 3%`) before paying `c_kept[b1]` (`+16.7 ms`), non-literal lookup (`+6.9 ms`), `3B` wiring (`+15.9 ms`), and backward reversal (`+21.3 ms`).
4. **Two-load law & the 10 GB/s gap:** Replacing one aligned `4B` load (`87.05%` L1 miss) with two loads (`131–167%` L1 miss) destroys the L2 saving on i9's `32 KiB L1d`. More broadly, reaching `83.88 ms` (`10.00 GB/s`) from `A1 retained ranks` (`94.49 ms`, `8.88 GB/s`) requires **`-10.6 ms` wall ≈ `-100 ms` CPU ×4** — nearly **2× the entire `4B → 2B` free cache ceiling (`-54.94 ms` CPU ×4)**. Future mathematical wins toward 10 GB/s must delete **constructor work** (like `RankGaps` did in `A1`) or **pre-Open stages** (`huffman_scan`, `mtf_rle2`, `pass1`, `induction`), not repack `edges`.

