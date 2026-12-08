# BWT-direct return-boundary links, Weiner-link compaction, and shared/batched irreducible-chain acquisition

- **Investigation:** `permutation-product-discovery--bwt-direct-return-boundaries` (mechanism
  `weiner-link-return-boundary-and-chain-duality`). Kind: **exact algorithm + structural theorems +
  constructive witnesses + held-out operation-count census + scoped obstructions.** No timing, no
  consumer benchmark, no catalogue row, no production/root code edits.
- **Frozen registration:** commit `98e30191471d82bb36996035d2512d7dcbe29c82`,
  [`registration.md`](../../../research/permutation-product-probes/bwt-direct-return-boundaries/registration.md)
  (SHA-256 `6dde1216…7fa5`), base `origin/master` `c40f43ca`.
- **Record & artifacts:** [`INVESTIGATION.md`](../../../research/permutation-product-probes/bwt-direct-return-boundaries/INVESTIGATION.md),
  [`check_theorems.py`](../../../research/permutation-product-probes/bwt-direct-return-boundaries/check_theorems.py),
  standalone `#![forbid(unsafe_code)]` Rust crate
  [`src/main.rs`](../../../research/permutation-product-probes/bwt-direct-return-boundaries/src/main.rs)
  (`cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release`
  clean; binary SHA-256 `611adfe9…abc7`), `findings.tsv`, `data/check_theorems.json`,
  `data/q3_heldout.tsv`, `data/q4_heldout.tsv`, `data/census.log`, `data/env.txt`, and
  `data/SHA256SUMS`.
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452`), SHA-256
  `82f65ace…9915`; 116 held-out Open-admitted blocks (`104,398,845` B, byte-identical admission to
  `derived-column-rle-constructor` / `irreducible-chain-derived-runs`).

## Structural theorems and exhaustive oracle (`Q1`: 0 failures)

For an arbitrary string `L[0..n)` (the extended BWT of its stable-`LF` cycles, including
non-primitive and multi-cycle columns) with `r` `L`-runs and corresponding `F`-bands
`B_m = [a_m, a_m + ℓ_m) ↦ R_m = [u_m, u_m + ℓ_m)`:

1. **Theorem 1 (eBWT Explicit-Weiner Completeness & Copy-Gap Certificate):** The explicit
   Weiner-link DFS starting from root `ε` (`{I(c)}`) and scanning only light children visits every
   finite branching vertex `P = ([ℓ_P, r_P), |P|, slink(P))` exactly once, assigns exact finite
   `LCP(g) = |P_g|` to every finite gap, and leaves unassigned precisely the copy gaps
   (`ω_g = ω_{g+1}`, `LCP = ∞`). Combined with prefix-tree RMQ LCA over active suffix-link
   ancestors, it constructs every return-boundary link `P ↦ H(P)` directly from `L` with zero
   inversion, no `SA`, and no text `T`.
2. **Theorem 2 (`O(r)`-Compaction of `T_WL(L)`):** Every leaf of `T_WL(L)` owns at least one
   irreducible pair (`L[g] ≠ L[g+1]`), so `#leaves(T_WL) ≤ r − 1`, `#branching(T_WL) ≤ r − 2`, and
   the unary-compacted explicit Weiner-link tree `T̃_WL(L)` has at most `2r − 2` nodes independent
   of `n`.
3. **Theorem 3 (Deficit Monotonicity):** Along every explicit Weiner link `P --c--> cP`,
   `|H(cP)| ≤ |H(P)| + 1`, equivalently `Δ(cP) ≥ Δ(P)` where `Δ(P) := |P| − |H(P)|`; equality
   `|H(cP)| = |H(P)| + 1` implies `H(cP) = c · H(P)` is itself an explicit Weiner link.
4. **Theorem 4 (Forward/Backward First-Hit Duality & Width-1 `F`-Band Extinction):**
   - For any section `W = I(w)`, `F_W` letter boundaries (`σ_D(W) − 1`) are **exact first-hits of
     `I(w)` descending `T_WL(L)`** (`LF` direction, pruning immediately upon `I(P) ⊆ I(w)`).
   - Dually (`#2525`), `L_W` run boundaries (`r_D(W) − 1`) are **exact first-hits of `I(w)`
     descending `Λ^-1`** (`FL` direction from `L`-run boundaries `τ`).
   - On gap coordinates `g ∈ [0, n−1)`, `Λ^-1` is defined strictly on interiors of width-`≥ 2`
     `F`-bands; every `F`-band cut is a `Λ^-1`-terminus, and width-1 `F`-bands propagate zero pairs.

**Exhaustive verification (`check_theorems.py`, 7.54 s, 0 failures):** all 18,030 strings in
`{a,b}^{≤12}` and `{a,b,c}^{≤8}` (`115,784` branching nodes, `97,802` Weiner links, `128,768`
finite + `17,128` copy gaps, `242,121` context cases, `129,344` `F_W` and `162,940` `L_W`
boundaries).

## Layer separation and `H`-jump compressibility (`Q2`)

- **Layer 1 (`{CST, LCP, H(P), F_W}`) vs Layer 2 (`{ρ_C, L_W}`):** Strictly separated even on
  primitive binary single-cycle BWTs: **`T1 = aababb` (`L1 = babbaa`) vs `T2 = aabbab` (`L2 = bbaaba`)**
  (`n = 6`) share identical ordered CST intervals, `LCP = [1,2,0,2,1]`, `H(P)`, and every `F_W`,
  yet have distinct `ρ_a` (`[2,0,1]` vs `[1,2,0]`) and `L_a` (`201` vs `120`). Smallest extended-BWT
  witness: `n = 4` (`abaa` vs `baaa`).
- **Layer 2 vs Layer 3 (`{η_W}`):** `aabbcc` vs `aaccbb` (verified) and `(σ−1)!` doublet family.
- **Uncompressed floor & `H`-jumps:** `a^{n−1}b` has `r = 2` and `V_branch = n − 1 = Θ(n)` with
  `1` `H`-jump; Fibonacci/Sturmian words (`r = 2`) have `k − 2 = Θ(log n)` `H`-jumps (maximum over
  all `{a,b}^{≤13}` at `r = 2`); Thue–Morse has `4..40` jumps at `n = 8..128`. On real Wikidata,
  however, `H`-jumps are dense (`3.21 r`).

## Held-out Wikidata operation-count census (`116` blocks, `104,398,845` B)

Exactness gate **PASS** on 116/116 blocks: `Σ σ_D = 422,571`, `Σ r_D = 741,399`, `C_word = 34,522,200`,
`C_bnd + hit_surv_1 = 20,374,832 + 694,815 = 21,069,647` (exact integer match to `#2525`),
`hit_step0 = 46,468` (exact integer match to `#2523` `d = 1`), 0 failures across `58.57M` nodes.

| Investigation arm / quantity | Held-out total | Relative scale | Frozen gate / verdict |
|---|---:|---:|---|
| `Q3` Full BWT-direct CST + `H(P)` (`V_branch` / `W_light`) | `58.57M` / `111.00M` | `0.561 n` / `1.063 n` (`9.25× v4d`) | **OBSTRUCTION** (exceeds inversion) |
| `Q3` Compacted `T̃_WL` (`leaves` + `weiner_branch`) | `2.57M` (`2.03M + 0.54M`) | `0.342 r` (`94.43% V` mono-`L`-run) | Theorem 2 structural witness |
| `Q3` Whole-tree `H`-jumps (`h_jumps_all` / `h_jumps_unary`) | `24.12M` / `21.85M` | `3.21 r` / `39.0%` unary edges | Defeats `O(r)` `Δ`-jump compression |
| `Q3` Pruned `T_WL` for `F_W(top_3gram)` (`V_pruned` / `W_pruned`) | `7.58M` / `20.80M` | `0.0726 n` / `0.199 n` (`1.73× v4d`) | **FAIL** (`W_pruned > 12.0M`; lacks `ρ_W, η_W`) |
| `Q4-M3` Width-1 `F`-band extinction (`r_w2` / `nonhit_cut0`) | `2.20M` / `5.84M` | `29.36% r` / **`86.33%` non-hits dead at step 0** | Exact step-0 global certificate |
| `Q4-M2` Width-`≥ 2` pruned pair squaring (`S_sq + Q_sq`) | `28.07M` (`20.56M + 7.51M`) | `0.269 n` (`2.34× v4d`) | **FAIL** (`> 6.0M`; non-seeded pairs fragment) |
| `Q4-M1` `F`-band wavefront batching (`B_wave` / `pair_moves`) | **`1.77M`** / `13.56M` | **`0.0169 n` (`0.147× v4d`)** / `0.130 n` | **CLEARS `B_wave ≤ 6.0M`** (`7.67×` coalescing); pair updates + `23.59M` fused word spelling remain open |

## Scope and smallest distinct next question

Pure mathematical discovery, exact oracles, constructive witnesses, and held-out operation counts
(no timing, no production change). `Q4-M1` + `Q4-M3` sharply narrow the open acquisition problem:
`86.33%` of non-hitting `L`-run boundaries vanish at step 0 and the remaining `1.62M` seeds touch
only `1.77M` distinct `(step, F-band)` activations, **but** still perform `13.56M` individual pair
translations and leave derived-code assignment and `23.59M` fused residual word bytes unsolved.
Smallest distinct next question: can monochromatic-`L`-run composed jumps eliminate the `13.56M`
pair-update floor for the `1.62M` surviving seeds while sharing word suffixes, or do pair-coordinate
updates plus suffix spelling bound any boundary-seeded constructor above `OpenCells` (`13.53M`)?
