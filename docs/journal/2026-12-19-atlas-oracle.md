# Attacking the Alternating 2-Step Literal-Pair Oracle (`D_alt_2step_lit_oracle`)

*19 December 2026. Part 1 integrates PR `#3763` (`research/atlas-paper-pricing`) after an independent audit against `origin/evidence` (`03357e9fa` -> squash commit `c3816feea` on `origin/master`). Part 2 investigates the #1 ceiling discovered by `#3763` — `D_alt_2step_lit_oracle` (`-38.1% m`, `96.24 ms` / `8.72 GB/s` on `10t_par_fused` at zero selection/wiring cost) — formalises it in Lean 4 (`research/lean-bwt/LeanBwt/TwoStepSelection.lean`), designs zero-`WordIET`, zero-random-lookup, zero-`new_id` streaming approximations, prices them through `research/cost-map/plan.py`, and benchmarks both isolated selection/wiring floors and 233/233 byte-exact end-to-end run-space kernels on canonical `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`). Zero `src/` edits and zero i9 runs queued.*

---

## Summary

1. **Part 1 — Independent Review & Integration of PR `#3763`:** Verified calibration, retrospective, and Rank-3 barrier numbers against physical `origin/evidence` bundles, fixed four real discrepancies in commit `03357e9fa14e5106ec1bdafadd72375546cc8e2e` (missing `Claim: none` PR header; stale hardcoded 116-block / 233-block baselines in `retrospective.py` reconciled to `calibrate.py`; mislabelled `put_bytes`/`bands_long` columns renamed to `spelling_bytes`/`long_codes`; unbacked exploratory `F`-skip parenthetical and dead `plan.py` branch removed), verified `coord.py head-sha` before and after, and squash-merged to `origin/master` as `c3816feea716d2580dd810acd9f85f89f5c8b937`.
2. **Part 2a — Exact Characterisation & Lean 4 Formalisation (`LeanBwt.TwoStepSelection`):**
   - `D_alt_2step_lit_oracle` partitions the forward first-return cycle `(S, Ψ_S)` from `mark` into maximal contiguous literal tour-runs separated by non-literal rows (`4,894,668` = `18.42%` of `m = 26,567,581`) and eliminates every odd-indexed literal in each run (`10,127,972` rows = **`-38.122%` of `m`**, `46.73%` of `21,672,913` literals, losing `1,416,969 / 2 = 708,484` rows to odd-length tour-runs).
   - **Non-locality proved formally and empirically:** On the 6-symbol BWT `t = "$abxab"` (all rows literal, `S = Set.univ`, `mark = 0`), adjacent rows `3` (`b$abxa`, cycle step `5`, odd -> eliminated) and `4` (`bxab$a`, cycle step `2`, even -> kept) share the **same maximal `L`-run** (`L[2] ≠ L[3] = L[4] ≠ L[5]`) and the **same `F`-bucket** (`F[3] = F[4]`). On all 233 Open Wikidata blocks, base oracle entropy is `H(E) = 0.9969 bits`; conditioning on `(L, F)` recovers only `0.0379 bits` (`54.82%` Bayes accuracy), `(L, F, F_2)` recovers `0.0660 bits` (`57.95%` across `71,542` 3-grams), and `(run_width, run_offset)` recovers `0.0030 bits` (`53.27%`).
   - **Lean 4 proofs (`research/lean-bwt/LeanBwt/TwoStepSelection.lean`):** Compiled cleanly (`lake build`: `1,849` jobs, `0` errors, `0` warnings, `0` `sorry`, axioms `[propext, Classical.choice, Quot.sound]` only across all 17 public theorems):
     - `twoStepLitElim_valid` and `subsetTour_bwt`: any `IsTwoStepLitElim` subset `E ⊆ S \ {mark}` yields a valid first-return representation on `R = S \ E` where surviving rows either keep their exact word or jump 2 steps with concatenated literal word `[L y, L z]`, recovering exact `List.ofFn t`.
     - `oracleAltElim_isTwoStepLitElim`: the greedy alternating oracle unconditionally satisfies `IsTwoStepLitElim`.
     - `oracleAltElim_not_local_LF` and `oracleAltElim_ne_any_LF_pred`: formal proof on `t = "$abxab"` that no predicate of `(L, F)` or `L`-runs equals `oracleAltElim`.
     - `bipartite1Elim_isTwoStepLitElim`, `debruijn2Elim_isTwoStepLitElim`, and the **Zero-Hole Predecessor Theorems** (`bipartite1Elim_zero_hole_pred`, `debruijn2Elim_zero_hole_pred`): disjoint 1-gram (`A ∩ B = ∅`) and 2-gram De Bruijn (`A_2 ∩ B_2 = ∅`) cuts are unconditionally valid and guarantee every predecessor sub-interval in `A` / `A_2` is 100% hole-free, enabling direct zero-`new_id` run-space wiring.
3. **Part 2b — Streaming Run-Space Construction, `plan.py` Pricing, and 233-Block Micro-Kernels:**
   - **Local independent-set ceilings:** Any zero-chain 1-gram cut (`L ∈ A, F ∈ B`) caps at **`-19.32% m`** (`-19.20%` held-out; per-block Max-Cut `-19.88%`) — below Rank 3's `-25%` gate. Crossing `-25%` locally requires 2-gram De Bruijn (`(L, F) ∈ A_2, (F, F_2) ∈ B_2`), which cuts **`-26.02% m`** (`-25.81%` held-out on `blocks[117..233]`, `6,913,765` elim, `L1 = 80.90%`, `L2 = 19.01%`, `wide = 0`, `233/233` byte-exact FNV-1a).
   - **`plan.py` budget (`price_oracle_attack.py`):** Break-even (`1.00× S_m`) on `10t_par_fused` is **`3.19 ns/elim`** (oracle) / **`3.32 ns/elim`** (2-gram De Bruijn) / **`3.36 ns/elim`** (1-gram bipartite); Rank 3's `0.35–0.50× S_m` gate allows **`1.12–1.68 ns/elim`** total added construction + wiring CPU (`1.12–1.60 ns/elim` on the oracle, `1.16–1.66 ns/elim` on 2-gram).
   - **Isolated micro-kernel floors (`selection_microbench`, 9-round median with `#[inline(never)]` kernels, anchored to production `OutQ` `0.211×` Pass-1 / `0.342×` wire):**
     - Bare `F_2` acquisition alone (`cnt_lf[F][L]` `+20.39 ms` VM + `f2_end[256^2]` transpose/prefix `14.19 ms` VM) already costs **`+9.56 ms` i9 10T = `1.38 ns/elim`** (`0.39× S_m` net) *before* evaluating a single predicate, checking thick-run boundaries (`C2`/`C3`), or wiring any edge.
     - Bare 1-gram `C1` predicate alone (`+16.62 ms` VM over `40.41 ms` bare `maximal()`) costs **`+4.60 ms` i9 10T = `0.90 ns/elim`** (`0.24× S_m` net) *before* `C2`/`C3` or wiring.
     - **The irreducible `W3` scatter floor** (zero selection, zero `C2`/`C3`, zero descriptors, static `bg_pack`):
       - **Pre-extracted flat 256-stream scatter on the exact `D_alt_2step_lit_oracle` eliminated set** (`6,352,988` thin runs, `10,127,972` rows, mean `w = 1.59`, zero record decoding) measures **`57.41 ms` VM -> `+19.66 ms` i9 10T = `1.94 ns/elim`** (`1.86 ns/elim` net = **`0.58× S_m`**) — failing Rank 3 (`<= 0.50×`, `1.12–1.60 ns/elim`) even with a `0.00 ns` oracle.
       - **Streaming `W3` directly from `blk.records`** over the `53,409` contiguous `B1 -> B2` `F`-intervals (`3,664,488` maximal thin `L`-runs, `6,725,282` scattered rows, mean `w = 1.84`) measures **`43.51 ms` VM -> `+14.90 ms` i9 10T = `2.22 ns/row`** (`2.14 ns/elim` net = **`0.64–0.67× S_m`**); combined with bare `F_2` acquisition (`+9.56 ms`) on 2-gram De Bruijn, `+F2 + stream W3` reaches **`1.06× S_m`** (`110.61 ms` wall, slower than shipped Open `110.04 ms`).
     - **Full byte-exact 233/233 run-space kernels (`streaming_select_kernel`):** `FULL_1GRAM_RUNSPACE` adds `+11.38 ns/elim` (`3.39× S_m`, `127.17 ms` wall = `6.60 GB/s`); `FULL_2GRAM_RUNSPACE` adds `+15.24 ns/elim` (`4.59× S_m`, `144.33 ms` wall = `5.81 GB/s`), with `W3` wiring delta alone at `+5.02 ns/elim` (`1.51× S_m`).
4. **Part 2c — Stop Verdict:** **Do not build a `src/` prototype and do not queue an i9 run.** Four independent walls — (1) global cycle-parity non-locality, (2) `F_2` acquisition cost vs the 1-gram `-19.9%` ceiling, (3) thick-run boundary interaction (`C2`/`C3`) on `22.3%` of candidate thin rows, and (4) the irreducible `W3` thin-run bigram-shattering duality (`>= 1.94 ns/elim` flat / `2.22 ns/row` streaming even with a 0.00 ns oracle) — close the entire zero-`WordIET` 2-step literal-pair contraction space on `10t_par_fused`.

---

## 1. Part 1 — PR `#3763` Independent Audit & Integration Receipt

All calibration, retrospective, and barrier figures in PR `#3763` (`research/atlas-paper-pricing`) were audited against physical `origin/evidence` bundles (`i9-bandwidth-budget/run-20261207T025937Z`, `distillate-i9/run-20261218T105848Z`, `wavefront-column-runs/run-20261207T015325Z`, `bench-branch-misprediction-i9/20261219T132301Z-b9ab5926c2bc-batch-0000`), `frontier/atlas/` receipts, `research/cost-map/calibrate_i9.py` (byte-for-byte reproducible against `i9-prices.json`), `test_plan.py` (`7/7` pass), and the 233-block TSVs.

Four issues were fixed in commit `03357e9fa14e5106ec1bdafadd72375546cc8e2e` on `research/atlas-paper-pricing`:

1. Prepended required `Claim: none` first line to PR `#3763` body (clearing `frontier check`).
2. Reconciled hardcoded 116-block (`E0 = 36.76`, `C0+E0 = 79.24`) and 233-block (`E0 = 71.78`, `C0+E0 = 155.51`) baselines in `research/atlas-pricing/retrospective.py` to compute dynamically from `i9-prices.json` + `block-costs.tsv` + `footprint-233.tsv`, matching `calibrate.py` (`C0 = 42.48 / E0 = 37.17 / C0+E0 = 79.65 ms` on 116 blocks; `C0 = 83.72 / E0 = 72.58 / C0+E0 = 156.31 ms` on 233 blocks), and regenerated `retrospective-summary.json`, `atlas-candidates-10t-par-fused.json`, `atlas-ranking-10t-par-fused.json`, `docs/journal/2026-12-19-atlas-paper-pricing.md`, and `frontier/atlas/valuations/2026-12-19-atlas-paper-pricing.md`.
3. Renamed mislabelled `put_bytes` / `bands_long` columns in `rank3_row_search.rs` and `results/rank3-wordiet-233.tsv` to `spelling_bytes` (`10,125,582`) / `long_codes` (`64,314`).
4. Removed an unbacked exploratory full-chain `F`-bucket skip parenthetical from the journal, fixed stale `prices_i9.json` docstrings, and removed a dead `if args.extra_op: pass` branch in `plan.py`.

Pre- and post-merge `coord.py head-sha` checks passed (`ok: true`), PR `#3760` remained open with no conflict, all diff-reachable CI checks were green, and PR `#3763` squash-merged to `origin/master` as `c3816feea716d2580dd810acd9f85f89f5c8b937`.

---

## 2. Part 2a — Exact Characterisation of `D_alt_2step_lit_oracle` and Lean 4 Proofs

### 2.1 Exact combinatorial definition

Let $L : \mathrm{Fin}\,n \to \Sigma$ be a BWT last column, $\pi = \mathrm{LF}_L = (\mathrm{sort}\,L)^{-1}$, $\psi = \Psi_L = \pi^{-1}$, and $S \subseteq \mathrm{Fin}\,n$ the Open retained row set (`m = 26,567,581` across the 233 Open Wikidata blocks) containing `mark` (`p`). Call $u \in S$ a **literal-out row** ($\mathrm{Lit}_S$) iff $\psi(u) \in S$ (equivalently `code[u] < 256`, forward first-return time `1`, emitting the 1-byte literal $F(u) = L(\psi(u))$).

Starting at `mark` and walking the forward first-return cycle $\psi_S = (\mathrm{firstReturn}\,\pi\,S)^{-1}$, `D_alt_2step_lit_oracle` (`rank3_row_search.rs:603–617`) partitions the cycle into maximal contiguous literal tour-runs $v_0, v_1, \dots, v_{k-1} \in \mathrm{Lit}_S$ separated by non-literal rows $S \setminus \mathrm{Lit}_S$ (and `mark`, which is forced kept). In each literal run of length $k$, it eliminates every odd-indexed literal $v_1, v_3, \dots, v_{2\lfloor k/2\rfloor - 1}$ ($\lfloor k/2 \rfloor$ rows per run).

On all 233 Open Wikidata blocks (`research/atlas-pricing/search-harness/src/bin/oracle_probe.rs`):

| Structural quantity (233 Open Wikidata blocks) | Exact count | Share |
|---|---:|---:|
| Retained Open rows `m` | `26,567,581` | `100.00%` of `m` |
| Literal-out rows (`code[u] < 256`) | `21,672,913` | `81.58%` of `m` |
| Non-literal rows (`code[u] >= 256`) | `4,894,668` | `18.42%` of `m` |
| Literal rows with literal predecessor (`u ∈ Lit_S ∧ π(u) ∈ Lit_S`) | `19,213,525` | `88.65%` of `Lit_S` |
| Maximal literal tour-runs: odd length / even length | `1,416,969` / `1,042,443` | odd-run loss `708,484` rows |
| **Oracle eliminated rows** | **`10,127,972`** | **`38.122%` of `m` (`46.73%` of `Lit_S`)** |

Because every literal tour-run of length $k$ is a path graph $P_k$ whose maximum independent set of edges (pairs $(v_{2j}, v_{2j+1})$) has size $\lfloor k/2 \rfloor$, `D_alt_2step_lit_oracle` is the **canonical maximum 2-step literal-pair contraction** along $(S, \psi_S)$.

### 2.2 Global cycle-parity non-locality (counterexample & 233-block entropies)

**Counterexample (`t = "$abxab"`, `n = 6`, all rows literal, `S = Set.univ`, `mark = 0`):**

| Row `i` | Sorted rotation | `F[i]` | `L[i]` | Forward step `k` from `mark = 0` | Oracle label |
|---:|---|:-:|:-:|---:|---|
| `0` | `$abxab` | `$` | `b` | `0` (mark) | **KEPT** |
| `1` | `ab$abx` | `a` | `x` | `4` (even) | **KEPT** |
| `2` | `abxab$` | `a` | `$` | `1` (odd) | **ELIMINATED** |
| **`3`** | **`b$abxa`** | **`b`** | **`a`** | **`5` (odd)** | **ELIMINATED** |
| **`4`** | **`bxab$a`** | **`b`** | **`a`** | **`2` (even)** | **KEPT** |
| `5` | `xab$ab` | `x` | `b` | `3` (odd) | **ELIMINATED** |

Rows `3` and `4` are **adjacent rows in the same maximal `L`-run** (`L[2] = '$' ≠ 'a' = L[3] = L[4] ≠ 'b' = L[5]`) and the **same `F`-bucket** (`F[3] = F[4] = 'b'`), yet receive opposite oracle labels because their occurrences of `"ab"` in the original text sit at positions `4` and `1` (odd spacing `3`). Replacing `"ab"` by any substring $w$ of length $k$ in `$wxw` with $|wx|$ odd extends the counterexample to arbitrary $k$-gram context.

Measured across all `21,672,913` literal rows of the 233 Open Wikidata blocks (`oracle_probe`):

| Conditioning observable | Conditional entropy (bits) | Mutual info `I(E; X)` (bits) | Bayes accuracy |
|---|---:|---:|---:|
| Unconditional `H(E)` | `0.9969` | `0.0000` | `53.27%` |
| `H(E \| run_w)` / `H(E \| run_w, run_off)` | `0.9939` | `0.0030` | `53.27%` |
| `H(E \| F)` | `0.9905` | `0.0064` | `53.41%` |
| `H(E \| L)` | `0.9792` | `0.0177` | `53.40%` |
| `H(E \| L, F)` | `0.9590` | `0.0379` | `54.82%` |
| `H(E \| L, F, F_2)` (`71,542` distinct 3-grams) | `0.9309` | `0.0660` | `57.95%` |

Adjacent literal rows inside the same thin `L`-run agree `92.92%` (`8,619,594 / 9,276,230`) because identical Wikidata JSON templates synchronize phase over long suffixes — **not** because local symbols determine parity: local `(L, F, F_2)` 3-grams recover only `6.6%` of the parity bit.

### 2.3 Lean 4 formalisation (`research/lean-bwt/LeanBwt/TwoStepSelection.lean`)

All structural results are machine-checked in [`research/lean-bwt/LeanBwt/TwoStepSelection.lean`](../../research/lean-bwt/LeanBwt/TwoStepSelection.lean) (exported by `LeanBwt.lean`), built with Lean `v4.37.1` (`lake build`: `1,849` jobs, `0` errors, `0` warnings, `0` `sorry`; `#print axioms` verified `[propext, Classical.choice, Quot.sound]` only on all 9 main theorems below and all 17 public theorems in the module):

| Theorem | Statement proved |
|---|---|
| `subsetTour_bwt` | For any non-empty block `t` and any retained subset `R` containing `bwtOrigPtr t`, taking `n` symbols of the forward `firstReturn`-tour from `bwtOrigPtr t` recovers `List.ofFn t`. |
| `twoStepLitElim_valid` | For any `IsTwoStepLitElim π S mark E` (`E ⊆ S`, `mark ∉ E`, literal-in `π x ∈ S`, literal-out `π.symm x ∈ S`, independent `π x ∉ E`), `R = S \ E` keeps `mark ∈ R` and every `z ∈ R` either preserves its exact `firstReturn` and `returnWord` or skips a single eliminated literal `y = π z ∈ E` with `firstReturnTime = 2`, `firstReturn π R z = π y ∈ R`, and `returnWord = [L y, L z]`. |
| `oracleAltElim_isTwoStepLitElim` | The exact greedy alternating oracle `oracleAltElim` (matching `rank3_row_search.rs:607–616`) unconditionally satisfies `IsTwoStepLitElim`. |
| `oracleAltElim_not_local_LF` & `oracleAltElim_ne_any_LF_pred` | On `witnessText = "$abxab"`, adjacent rows `3` and `4` satisfy `L 2 ≠ L 3 = L 4 ≠ L 5` and `F 3 = F 4`, yet `3 ∈ oracleAltElim` and `4 ∉ oracleAltElim`; hence no predicate `P (L i) (F i)` agrees with `oracleAltElim`. |
| `bipartite1Elim_isTwoStepLitElim` & `bipartite1Elim_zero_hole_pred` | Any disjoint 1-gram bipartition `Disjoint A B` satisfies `IsTwoStepLitElim`, and every `F`-bucket `F u ∈ A` is 100% hole-free (`u ∉ E`). |
| `debruijn2Elim_isTwoStepLitElim` & `debruijn2Elim_zero_hole_pred` | Any disjoint 2-gram De Bruijn bipartition `Disjoint A₂ B₂` satisfies `IsTwoStepLitElim`, and every predecessor 2-gram sub-interval `(F u, F₂ u) ∈ A₂` is 100% hole-free (`u ∉ E`), formally justifying zero-`new_id` predecessor addressing `f2_kept_start[a][b] + u_in_ab[a]`. |

---

## 3. Part 2b — Streaming Run-Space Approximations, `plan.py` Pricing, and 233-Block Measurements

### 3.1 Local zero-chain ceilings and zero-`new_id` run-space designs

Without walking the cycle, any zero-chain 2-step elimination must enforce independence via a disjoint cut on local context (`oracle_probe`, deterministic sorted vertex order, 233 Open Wikidata blocks):

- **1-gram bipartite (`L ∈ A, F ∈ B`, `A ∩ B = ∅`):** Static train/test cut (`blocks[0..117]` -> `blocks[117..233]`) eliminates `5,134,133` rows = **`-19.32% m`** (`-19.20%` held-out; per-block Max-Cut `-19.88%`) — **below Rank 3's `-25%` gate even at zero cost.**
- **2-gram De Bruijn bipartite (`(L, F) ∈ A_2, (F, F_2) ∈ B_2`, `A_2 ∩ B_2 = ∅`):** Static train/test cut eliminates `6,913,765` rows = **`-26.02% m`** (`-25.81%` held-out on `blocks[117..233]`; global static Max-Cut `-26.04%`, per-block Max-Cut `-26.58%`) — the **cheapest local independent-set rule that clears `-25% m`**, with `L1 = 80.90%`, `L2 = 19.01%`, `wide = 0`, `max_codes = 2685`, and **233/233 byte-exact FNV-1a** (`streaming_select_kernel.rs`).

Both run-space designs eliminate `WordIET` strips, random `next`/`new_id` lookups, and post-wiring compaction by exploiting the **Zero-Hole Predecessor Theorem** (`debruijn2Elim_zero_hole_pred`):

1. Because every eliminated row $v \in E$ has predecessor $u = \mathrm{LF}(v)$ lying in a hole-free $F$-bucket (`1-gram`) or 2-gram sub-interval $I_{a,b}$ (`2-gram`), $u$'s compacted index $\rho(u)$ is known monotonically in $v$-order via a per-byte cursor `u_in_ab[a]` with **zero `new_id[]` array**.
2. During Pass 1, eliminated rows $v \in E$ are omitted from `q_ranks` writes (skipping `F`-bucket numbering on eliminated rows while keeping the thick-run boundary conditions `C2`: `v` not in thick run, `C3`: predecessor `u` not in thick run).
3. During wiring (`W3`), scanning the thin runs of $v \in E$ reads $v$'s kept forward destination $w$ sequentially from `q_ranks[F(v)]` and writes the contracted 2-byte edge `(w, code(L(v), F(v)))` directly to `edges_new[rho(u)]`.

### 3.2 `plan.py` pricing on `10t_par_fused` (`price_oracle_attack.py`)

Before building any `src/` prototype, all theoretical ceilings, isolated micro-kernel lower bounds (`selection_microbench.rs`, 9-round median with `#[inline(never)]` kernels, anchored to production `OutQ` Pass-1 `145.11 ms` VM -> `30.57 ms` i9 10T = `0.211×` and `wire_outq` `35.10 ms` VM -> `12.02 ms` i9 10T = `0.342×`, avg `0.277×`), and 233/233 byte-exact end-to-end kernels (`streaming_select_kernel.rs`) were priced directly through `research/cost-map/plan.py atlas-rank --mode 10t_par_fused` (`results/oracle-attack-10t-par-fused.json`):

| Candidate (`10t_par_fused`, Wikidata ×4 = `838.80 MB`) | `Δm%` | `S_m` (1× ms) | `C_add` (1× ms) | `C_add / S_m` | Break-even `ns/elim` | `C_add` `ns/elim` | Wall ms | GB/s | Rank-3 gate |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `Oracle: D_alt_2step_lit` (0-cost ceiling) | `-38.1%` | `32.36` | `-0.82` | `-0.03×` | `3.19` | `-0.08` | `96.24` | `8.72` | PASS (`<=0.35`) |
| `2-gram De Bruijn`: 0-cost ceiling | `-26.0%` | `22.95` | `-0.56` | `-0.02×` | `3.32` | `-0.08` | `100.26` | `8.37` | PASS (`<=0.35`) |
| `1-gram Bipartite`: 0-cost ceiling | `-19.3%` | `17.26` | `-0.41` | `-0.02×` | `3.36` | `-0.08` | `102.69` | `8.17` | FAIL (`Δm < 25%`) |
| `2-gram De Bruijn`: `+F2 acquisition floor only` | `-26.0%` | `22.95` | `+9.01` | **`0.39×`** | `3.32` | `1.30` | `104.24` | `8.05` | Burns `0.35×` before pred/C2/C3/wire |
| **`Oracle: D_alt_2step_lit + flat W3 floor`** | `-38.1%` | `32.36` | **`+18.85`** | **`0.58×`** | `3.19` | **`1.86`** | `104.42` | `8.03` | **FAIL (`>0.50×`)** |
| `1-gram Bipartite`: `+C1 pred floor only` | `-19.3%` | `17.26` | `+4.18` | `0.24×` | `3.36` | `0.81` | `104.60` | `8.02` | FAIL (`Δm < 25%`) |
| **`Oracle: D_alt_2step_lit + stream W3 floor`** | `-38.1%` | `32.36` | **`+21.63`** | **`0.67×`** | `3.19` | **`2.14`** | `105.58` | `7.94` | **FAIL (`>0.50×`)** |
| **`1-gram Bipartite: +stream W3 floor only`** | `-19.3%` | `17.26` | **`+10.96`** | **`0.64×`** | `3.36` | **`2.14`** | `107.42` | `7.81` | **FAIL (`>0.50×`)** |
| `1-gram Bipartite`: `+C1 pred + stream W3 floor` | `-19.3%` | `17.26` | `+15.56` | **`0.90×`** | `3.36` | `3.03` | `109.33` | `7.67` | **FAIL (`>0.50×`)** |
| `2-gram De Bruijn`: `+F2 + flat W3 floor` | `-26.0%` | `22.95` | `+21.79` | **`0.95×`** | `3.32` | `3.15` | `109.56` | `7.66` | **FAIL (burns 95% before pred/C2/C3)** |
| **`BASE: Open (LIMIT=16, shipped)`** | `0.0%` | `0.00` | `0.00` | `—` | `—` | `—` | **`110.04`** | **`7.62`** | Baseline |
| `2-gram De Bruijn`: `+F2 + stream W3 floor` | `-26.0%` | `22.95` | `+24.33` | **`1.06×`** | `3.32` | `3.52` | **`110.61`** | `7.58` | **SLOWER than Open** |
| `2-gram De Bruijn`: `+measured W3 wire delta only` | `-26.0%` | `22.95` | `+34.68` | **`1.51×`** | `3.32` | `5.02` | **`114.92`** | `7.30` | **SLOWER than Open** |
| `1-gram Bipartite`: `FULL_1GRAM_RUNSPACE` (233/233) | `-19.3%` | `17.26` | `+58.44` | **`3.39×`** | `3.36` | `11.38` | **`127.17`** | `6.60` | **SLOWER than Open** |
| `2-gram De Bruijn`: `FULL_2GRAM_RUNSPACE` (233/233) | `-26.0%` | `22.95` | `+105.38` | **`4.59×`** | `3.32` | `15.24` | **`144.33`** | `5.81` | **SLOWER than Open** |

*(Note: `plan.py` credits `-0.08 ns/elim` in `pass1` when `m` drops, so gross `F_2` acquisition `+1.38 ns/elim` appears as `+1.30 ns/elim` net `C_add`, gross flat oracle `W3` scatter `+1.94 ns/elim` appears as `+1.86 ns/elim` net, and gross streaming `W3` scatter `+2.22 ns/row` appears as `+2.14 ns/elim` net.)*

### 3.3 Isolated selection & wiring micro-kernel receipts (`selection_microbench`)

Median of 9 rounds across all 233 Open Wikidata blocks (`corpora/wikidata.bz2`), with each micro-kernel isolated as `#[inline(never)]` and exact row counts assert-checked:

| Isolated kernel | Structural count | VM median (ms) | i9 10T est (ms) | Gross `ns/row` or `ns/elim` |
|---|---|---:|---:|---:|
| Anchor: production `OutQ` Pass 1 | `14,387,749` thin runs | `145.11` | `30.57` (`0.211×`) | — |
| Anchor: production `wire_outq` | `26,567,581` rows | `35.10` | `12.02` (`0.342×`) | — |
| Bare `maximal()` scan | `14,387,749` thin runs | `40.41` | `11.18` (`0.277×`) | — |
| `Δ`: fuse 1-gram `C1` predicate into `maximal()` | `4,319,310` `A->B` thin runs | `+16.62` | `+4.60` | **`0.90`** (on `5,134,133`) |
| `Δ`: fuse `cnt_lf[F][L]` histogram into `maximal()` | `14,387,749` thin runs | `+20.39` | `+5.64` | **`0.82`** (on `6,913,765`) |
| Standalone `f2_end[256^2]` transpose + prefix sum | `233 × 65,536` entries | `14.19` | `+3.92` | **`0.57`** (on `6,913,765`) |
| **Bare `F_2` acquisition (`cnt_lf` + `f2_end`)** | before pred / `C2` / `C3` / wire | `+34.58` | **`+9.56`** | **`1.38`** (on `6,913,765`) |
| **Flat `W3` floor (`B1 -> B2`, pre-extracted)** | `3,664,488` maximal thin runs (`6,725,282` rows, mean `w = 1.84`) | `36.31` | `+12.44` | **`1.85`** (on `6,725,282` rows) |
| **Flat `W3` floor (exact `Oracle`, pre-extracted)** | `6,352,988` thin runs (`10,127,972` rows, mean `w = 1.59`) | **`57.41`** | **`+19.66`** | **`1.94`** (on `10,127,972` rows) |
| **Streaming `W3` floor (`B1 -> B2` records)** | `53,409` `F`-spans -> `3,664,488` maximal thin runs (`6,725,282` rows) | **`43.51`** | **`+14.90`** | **`2.22`** (on `6,725,282` rows) |

---

## 4. Part 2c — Exact Four-Wall Obstruction (Why It Cannot Be Had for `1–2 ns/elim`)

The Rank-3 gate requires total added construction + wiring CPU of at most **`1.12–1.68 ns/elim`** (`0.35–0.50× S_m`; `1.12–1.60 ns/elim` on the oracle, `1.16–1.66 ns/elim` on 2-gram De Bruijn). The investigation proves this is blocked by **four separate walls**, the fourth of which kills even a hypothetical **0.00 ns** oracle:

1. **Wall 1 — Global Cycle-Parity Information Barrier:**
   The oracle's eliminated set is the odd-index parity along the global forward permutation cycle `(S, Ψ_S)` anchored at non-literal rows and `mark`. As proved formally in `oracleAltElim_not_local_LF` (`t = "$abxab"`) and measured on 233 blocks (`I(E; L, F, F_2) = 0.0660 bits`, `I(E; run_w, run_off) = 0.0030 bits`), this bit is not a local function of `L`-runs, `(L, F)` bigrams, or `(L, F, F_2)` trigrams. Computing the true parity requires chasing `(S, Ψ_S)`, which is the exact `L2`/`L3` pointer-chase we are trying to shrink.
2. **Wall 2 — Local Independent-Set Ceiling vs `F_2` Acquisition Cost:**
   Without cycle chasing, a zero-chain local selection must cut the De Bruijn graph cleanly. A 1-gram cut `(L ∈ A, F ∈ B)` uses only information already live in Pass 1 (`L` and `F`), but caps at `-19.32% m` (`-19.88%` per-block Max-Cut) — missing Rank 3's `-25%` gate. Crossing `-25%` requires 2-gram De Bruijn (`-26.02% m`), which needs `F_2(v)` — the second column of the BWT matrix. Because `F_2` boundaries are the row-major prefix sums of the transposed `(L, F)` frequency matrix `cnt_lf[F][L]`, merely acquiring `F_2` (`+20.39 ms` VM histogram + `14.19 ms` VM transpose/prefix = **`+9.56 ms` i9 10T = `1.38 ns/elim`**, `0.39× S_m` net) consumes the entire `0.35×` ideal budget before a single predicate, thick-run boundary check, or edge write executes.
3. **Wall 3 — Thick-Run Boundary Interaction (`C2`/`C3`) and Run-to-Elim Ratio (`2.80×`):**
   Every literal-pair contraction $u \to v \to w$ requires both `v` (`C2`) and its predecessor `u = LF(v)` (`C3`) to be literal (non-thick) rows; otherwise a thick run bridges two eliminated rows or forces multi-byte word concatenation. On the 233 Open Wikidata blocks, **`1,519,837` candidate `A -> B` thin rows (`22.3%`)** fail `C2` or `C3`. Testing `C3` requires tracking whether `u = LF(v)` falls inside a thick run of `L`, which is only known *after* Pass 1 has classified all `14.39M` thin runs (`2.80` runs per eliminated row), adding an extra run-space pass or per-run interval check on top of `C1`.
4. **Wall 4 — The Irreducible Run-Space Wiring / Bigram-Code Shattering Duality (`>= 1.94 ns/elim` flat, `2.22 ns/row` streaming even with a 0.00 ns oracle):**
   This is the decisive barrier. Contracting $u \xrightarrow{F(u)} v \xrightarrow{F(v)} w$ into a single 2-byte edge $u \xrightarrow{(L(v), F(v))} w$ must join two orthogonal orders:
   - **`u`-order (`FBucket1Hop`, `#3763`):** Writing `edges_new[rho(u)]` is sequential, but reading $w$ from `q_ranks[F(v)]` is a non-contiguous gather plus scalar branch break (`4.05 ns/row`, `9.51× S_m`).
   - **`v`-order (`W3`, this study):** Reading $w$ from `q_ranks[F(v)]` is sequential, **but** $u = \mathrm{LF}(v)$ lies in `F`-bucket $a = L(v)$ and emits bigram code `(L(v), F(v))`. Both the destination stream `u_cursor[L(v)]` and the bigram code change on **every thin `L`-run**! On the exact `D_alt_2step_lit_oracle` eliminated set (`10,127,972` rows), those rows shatter into **`6,352,988` thin `L`-runs** of mean width **`1.59` rows**; even if selection were completely `L`-independent — just `53,409` contiguous `F`-intervals (`229/block`) for `F ∈ B_1, F_2 ∈ B_2` — those intervals shatter into **`3,664,488` thin `L`-runs** of mean width **`1.84` rows** (a **`17–20×` fragmentation** relative to production Open's `32.1`-row AVX2 `WordIET` bands, which wire at `0.214 ns/row`!).
   - Scattering even a **pre-extracted flat list** of the exact `10.13M` oracle-eliminated thin runs into `256` active `edges_new` write cursors (`selection_microbench` Flat `W3` oracle floor: zero record decoding, zero selection, zero `C2`/`C3`, zero descriptors, static `bg_pack`) costs **`57.41 ms` VM -> `+19.66 ms` i9 10T = `1.94 ns/elim`** (`1.86 ns/elim` net = **`0.58× S_m`**); streaming directly from `blk.records` over the `53,409` `B1 -> B2` spans costs **`43.51 ms` VM -> `+14.90 ms` i9 10T = `2.22 ns/row`** (`2.14 ns/elim` net = **`0.64–0.67× S_m`**) — **exceeding the entire `1.12–1.68 ns/elim` (`0.35–0.50× S_m`) Rank-3 budget even if the oracle selection itself were handed over for `0.00 ns`!** On 2-gram De Bruijn, combining bare `F_2` acquisition with streaming `W3` reaches `1.06× S_m` (`110.61 ms` vs `110.04 ms` baseline), and the measured byte-exact `W3` wiring delta alone is `+5.02 ns/elim` (`1.51× S_m`).

**Decision (Part 2c):** Stop here. No `src/` prototype is built and no i9 benchmark run is queued. Any future `m`-cutting mechanism that clears `10t_par_fused` (`< 110.04 ms`, `> 7.62 GB/s`) cannot rely on thin-run literal-pair contractions (whose `1.59–1.84`-row run width destroys `WordIET`'s SIMD band amortisation) or `WordIET` strips (`~60 ns` per strip): it would have to contract rows *in bulk* at band/interval granularity without fragmenting writes by `L(v)`.

---

## 5. Reproducibility & Verification Ledger

All artifacts live on branch `research/atlas-oracle` (base `origin/master` = `c3816feea`):

- **Independent review audit fixes on PR `#3768`:**
  - Verified `research/lean-bwt/LeanBwt/TwoStepSelection.lean` with Lean `v4.37.1` (`lake build`: `1,849` jobs, `0` errors, `0` warnings, `0` `sorry`, `[propext, Classical.choice, Quot.sound]` only on all 17 public theorems).
  - Sorted `HashMap` vertex lists before greedy 2-gram De Bruijn Max-Cut in `oracle_probe.rs` and `streaming_select_kernel.rs` so all counts are 100% deterministic across runs.
  - Fixed `selection_microbench.rs` to isolate each micro-kernel as `#[inline(never)]`, merge maximal runs inside `B1 -> B2` spans (eliminating `164,765` 127-capped thick-tail records and asserting exact `6,725,282` scattered rows), divide every `ns/row` rate by its actual scattered/eliminated row count (correcting an earlier `1.40×` denominator mismatch that divided `7.17M`-row scatter time by `5.13M` rows to give `3.03 ns/elim`), and replace a broken `Pure 256-stream floor` loop with clean pre-extracted flat 256-stream scatter floors on both `B1 -> B2` (`1.85 ns/row`) and the exact `D_alt_2step_lit_oracle` eliminated set (`1.94 ns/elim`).
  - Re-ran all three harness binaries and `price_oracle_attack.py` and reconciled `oracle-attack-candidates.json`, `oracle-attack-10t-par-fused.json`, and this journal.
- **Lean 4 formalisation:** `research/lean-bwt/LeanBwt/TwoStepSelection.lean` (exported from `research/lean-bwt/LeanBwt.lean`):
  - `lake build` in `research/lean-bwt`: `1,849` jobs, `0` errors, `0` warnings, `0` `sorry`.
  - `#print axioms` on all 9 main theorems (and all 17 public theorems in the module): `[propext, Classical.choice, Quot.sound]` only.
- **233-block probes & micro-kernels (`#![forbid(unsafe_code)]`, `0` warnings under `cargo check`):**
  - `cargo run --release --manifest-path research/atlas-pricing/search-harness/Cargo.toml --bin oracle_probe -- corpora/wikidata.bz2`
  - `cargo run --release --manifest-path research/atlas-pricing/search-harness/Cargo.toml --bin selection_microbench -- corpora/wikidata.bz2 9`
  - `cargo run --release --manifest-path research/atlas-pricing/search-harness/Cargo.toml --bin streaming_select_kernel -- corpora/wikidata.bz2 3` (`233/233` exact FNV-1a on `BASE_OPEN`, `FULL_1GRAM_RUNSPACE`, `FULL_2GRAM_RUNSPACE`).
- **`plan.py` pricing & receipts:**
  - `python3 research/atlas-pricing/price_oracle_attack.py` -> writes `research/atlas-pricing/results/oracle-attack-candidates.json` and `research/atlas-pricing/results/oracle-attack-10t-par-fused.json`.
  - `python3 research/cost-map/test_plan.py` -> `7/7` pass.
