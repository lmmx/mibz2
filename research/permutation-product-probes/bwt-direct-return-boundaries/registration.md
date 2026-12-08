# Registration: BWT-direct return-boundary links, Weiner-link compaction, and shared/batched irreducible-chain acquisition

Frozen on 6 December 2026 on `origin/master` `c40f43caff5bd10cc618afdbbf15792382da26eb`, before
any implementation, exhaustive check, or held-out census.
Investigation `permutation-product-discovery--bwt-direct-return-boundaries`, mechanism
`weiner-link-return-boundary-and-chain-duality`, session `cd0a61ba98d5`.

## Premises and non-duplication

Draws on (provenance pins at `c40f43ca`):

- Return-boundary theorem (`docs/journal/2026-12-05-algebra-of-computational-structures/return-boundaries-and-the-implicit-context-family.md`) and its extended-BWT generalisation (`extended-derived-bwts-and-the-primary-index.md`, `#2520`): on the ordered compact context tree of any extended BWT `L[0..n)`, the family of all canonical derived BWT columns `{L_W}` determines and is determined by the return-boundary links `P -> H(P)` on finite gaps, the copy-gap positions (`LCP = ∞`), and the first-return permutations `ρ_C` on each first-letter section `C`.
- Induction-band correspondence (`frontier/atlas/products/2026-12-06-induction-band-correspondence.md`, `#2524`): endpoint induction from `L`-runs yields `r_D` bands on `I(w)`, with `r_D ≤ r` and an elimination floor of `r - r_D = 6.77M` steps vs `v4d`'s `11,996,922` steps.
- Irreducible-chain derived-run theorem (`frontier/atlas/products/2026-12-06-irreducible-chain-derived-runs.md`, `#2525`): `r_D(I) - 1 = #{L-run boundaries τ whose Λ^-1 chain enters I's interior}`, with a **scoped STOP** on individual row-level chain seeding (`C_bnd = 21.07M = 0.202 n`, `C_word = 34.52M = 0.331 n`, total `0.532 n > 0.25 n`).
- Derived-column RLE constructor STOP (`frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md`) and live consumer investigations (`derived-column-move-structure`, `derived-move-branchless`): **no duplicate consumer benchmark, no timing, no production/root code edits, no retry of row-level chain seeding or `v4d`/`v4e` elimination.**

## Definitions

Let `L[0..n)` be an arbitrary string over an ordered alphabet `Σ` of size `σ` (equivalently, the extended BWT of the multiset of cycles of its stable `LF` permutation `LF(i) = C[L[i]] + rank_{L[i]}(L, i)`, `FL = LF^-1`), with `r` maximal equal-letter runs `R_0, …, R_{r-1}` in `L`.

- **F-bands:** Under `LF`, the `r` `L`-runs `R_m = [u_m, u_m + ℓ_m)` map bijectively to `r` maximal slope-`+1` intervals `B_m = [a_m, a_m + ℓ_m)` in `F`-space (`FL(j) = j + (u_m - a_m)` for `j ∈ B_m`). Their `r - 1` boundaries `(a_m - 1, a_m)` are the **F-band cuts**.
- **Pair LF (`Λ`):** `Λ(i, i+1) = (LF(i), LF(i)+1)`, defined iff `L[i] = L[i+1]` (off the `r - 1` irreducible pairs / `L`-run boundaries `τ`). Its inverse `Λ^-1(j, j+1) = (FL(j), FL(j)+1)` is defined iff `(j, j+1)` is an interior pair of an `F`-band (not an `F`-band cut).
- **Explicit Weiner-link tree `T_WL(L)`:** Rooted at `ε` (interval `[0, n)`, child partition `{I(c)}`). A finite branching (right-special) context `P` has BWT interval `I(P) = [ℓ_P, r_P)` partitioned into `k ≥ 2` maximal non-empty child sub-intervals `I_1, …, I_k`. An **explicit Weiner link** `P --c--> cP` exists iff letter `c` occurs in `L` inside at least two distinct child sub-intervals of `P`; its child partition is `{LF(I_j, c) : c ∈ L[I_j]}`.
- **Return-boundary link `H(P)` and deficit `Δ(P)`:** For each finite branching context `P`, `H(P)` is the longest prefix of `P` occurring again wholly inside `P` at a positive offset (with `H(P) = ε` if none). Define the deficit `Δ(P) := |P| - |H(P)|`. An **$H$-jump** is an explicit Weiner link `P --c--> cP` with `Δ(cP) > Δ(P)` (equivalently `|H(cP)| < |H(P)| + 1`).
- **Context section `W = I(w)`:** On held-out Wikidata blocks, `w = top_3gram` with the receipts' exact tie-break (longest interval, then smallest `lo`). Pure cyclic `I(w)` (primary-row correction accounted separately per `#2520`/`#2524`).

## Frozen questions, conjectures, and decision rules

### Q1. Direct BWT-to-CST/LCP/copy-gap/`H(P)` construction and structural identities (proofs + exhaustive checks)

Prove and exhaustively verify four exact structural theorems for arbitrary extended BWTs `L ∈ Σ^n`:

1. **Theorem 1 (eBWT Explicit-Weiner Completeness & Copy-Gap Certificate):** Starting from `ε` with `{I(c)}`, the explicit Weiner-link DFS (scanning only light children to propose candidate `c` and verifying multi-child occurrence via `LF`/rank) visits every finite branching context `P` exactly once, assigns the exact finite `LCP(g) = |P_g|` to every finite gap `g`, and leaves unassigned precisely the copy gaps (`ω_g = ω_{g+1}`, `LCP = ∞`). Combined with prefix-tree LCA over active suffix-link ancestors, this constructs every `H(P)` directly from `L` without full inversion, `SA`, or text `T`.
2. **Theorem 2 (`O(r)`-Compaction of `T_WL(L)`):** Every leaf of `T_WL(L)` owns at least one irreducible pair (`L`-run boundary `τ`). Hence `#leaves(T_WL) ≤ r - 1`, `#branching(T_WL) ≤ r - 2`, and the unary-compacted explicit Weiner-link tree `T̃_WL(L)` has at most `2r - 2` nodes independent of `n`.
3. **Theorem 3 (Weiner-Link Deficit Monotonicity):** For every explicit Weiner link `P --c--> cP`, `|H(cP)| ≤ |H(P)| + 1`, equivalently `Δ(cP) ≥ Δ(P)`; equality `|H(cP)| = |H(P)| + 1` implies `H(cP) = c · H(P)` is itself an explicit Weiner link (or `c` when `H(P) = ε`).
4. **Theorem 4 (Forward/Backward First-Hit Duality & Width-1 F-Band Extinction):**
   - **Forward (`F_W` letter boundaries, count `σ_D(W) - 1`):** An inner gap `g` of `I(w)` separates two forward return words (`F_W(g) ≠ F_W(g+1)`, i.e. `|H(P_g)| < |w|`) iff `P_g` is a **first-hit of `I(w)` descending `T_WL(L)`** (`LF` direction, pruning immediately upon `I(P) ⊆ I(w)`).
   - **Backward (`L_W` run boundaries, count `r_D(W) - 1`, `#2525`):** An inner gap `g` of `I(w)` separates two backward return words iff `g` is a **first-hit of `I(w)` descending `Λ^-1`** (`FL` direction from `L`-run boundaries `τ`).
   - **Width-1 F-Band Extinction:** `Λ^-1` is defined strictly on interior pairs of width-`≥ 2` `F`-bands; every `F`-band cut is a `Λ^-1`-terminus, and width-1 `F`-bands propagate zero pairs.

**Exhaustive oracle:** Check Theorems 1–4 and exact equality of BWT-direct `LCP`, copy gaps, `H(P)`, `F_W`, and pruned first-hit `F_W` against an independent rotation-sort / extended-BWT reference across ALL strings `L ∈ {a,b}^n` (`n ≤ 12`) and `L ∈ {a,b,c}^n` (`n ≤ 8`), every occurring context `1 ≤ |w| ≤ 3`. Zero mismatches required.

### Q2. Layer separation, constructive obstructions, and `H`-jump compressibility

Explicitly separate acquisition of:
1. **Boundary links `{P -> H(P)}` and `{F_W}`** (combinatorial, BWT-direct via Q1),
2. **First-letter return permutations `{ρ_C}`** (depth-1 orbit routing required to obtain `L_W(j) = F_W(ρ_W(j))`),
3. **Exact emission `{η_W}`** (byte spellings, lost by the entire canonical family per the doublet family and `#2520`).

Test and verify:
- **Uncompressed size obstruction:** `V_branch = n - 1 = Θ(n)` at `r = 2` (`a^{n-1}b`), forcing `Ω(n)` steps for any uncompressed enumeration of all branching vertices.
- **`H`-jump compressibility along unary Weiner chains:** Measure `#H-jumps` (`Δ(cP) > Δ(P)`) on low-`r` parametric families (`a^{n-1}b`, Fibonacci/Sturmian words with `r = 2`, Thue–Morse, and an exhaustive search over `{a,b}^n`, `n ≤ 14` and `{a,b,c}^n`, `n ≤ 9` for maximum `H`-jumps per run `r` and per unary chain). Determine whether `H(P)` admits an `O(r)` or `O(r log n)` compressed representation or admits an adversarial obstruction.

### Q3. Held-out Wikidata census of BWT-direct Weiner-link CST + `H(P)` (counts only, 116 blocks)

On the exact 116 held-out Open-admitted Wikidata blocks (`104,398,845` B, corpus `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, byte-identical admission to `derived-column-rle-constructor` / `irreducible-chain-derived-runs`):

- **Exactness gate:** Reproduce `Σ σ_D = 422,571` (from pruned first-hit `T_WL(L)` on `I(top_3gram)`) and `Σ r_D = 741,399` (from `Λ^-1` chains) row-for-row against direct `LF`-walk ground truth on all 116/116 blocks. Any discrepancy halts and is diagnosed before interpreting counts.
- **Full-family metrics:** `V_branch`, `leaves(T_WL)`, `branching(T_WL)`, unary nodes, monochromatic-`L`-run unary nodes, total light-child symbol queries `W_light`, total light-child `L`-run pieces `R_light`, and `#H-jumps` (full tree and on unary chains).
- **Single-section pruned metrics (stopping immediately on `I(P) ⊆ I(top_3gram)`):** `V_pruned`, `W_pruned`, `R_pruned`.
- **Frozen decision rule (Q3):** BWT-direct explicit Weiner-link acquisition of `F_W` (or `{H(P)}`) is *economically promising* only if `V_pruned ≤ 0.15 n` (`15.66M`) AND `W_pruned ≤ 12.0M` (`≤ 1.0×` `v4d` steps). Otherwise record a scoped obstruction quantifying the gap between BWT-direct informational sufficiency and economical acquisition.

### Q4. Shared / batched acquisition via the irreducible-chain first-hit theorem (counts only, 116 blocks)

Respecting `#2525`'s STOP on individual row-level chain seeding, evaluate three materially different shared/batched mechanisms for acquiring the exact `r_D - 1` run boundaries of `L_D` on `I(top_3gram)` (with word-spelling cost explicitly separated and never omitted):

- **M1 (`F`-band wavefront batching):** Level-synchronous `Λ^-1` grouped by `F`-band. Count distinct `(step, F-band)` activations `B_wave` and mean batch occupancy `C_bnd / B_wave` against `C_bnd = 21,069,647`.
- **M2 (Width-`≥ 2` pruned pair-domain squaring `Φ_k^{≥ 2}`):** Start from `Φ_0^{≥ 2}` = all `F`-bands of width `≥ 2` with `I(w)` excised (splitting boundary-crossing bands and marking immediate hits). Iteratively compose `Φ_k = Φ_{k-1} ∘ Φ_{k-1}` (`k = 1, 2, …` until no width-`≥ 2` unabsorbed pieces remain), **pruning every piece of width 1** after each round (exact by the Width-1 `F`-Band Extinction Lemma) and recording absorbed hits into `I(w)`. Resolve the `r - 1` `L`-run boundaries through the pruned hierarchy (charging every piece scanned/emitted `S_sq = Σ_k |Φ_k^{≥ 2}|` plus seed-resolution queries `Q_sq`), and verify 100% row-for-row exactness of the resulting `L_D` boundaries (`Σ r_D = 741,399`) on all 116 blocks.
- **M3 (Step-`t` extinction & global `F`-band certificate census):** Measure exact chain extinction at `t = 0` (`τ` is already an `F`-band cut), `t = 1`, `t = 2`, `t = 4`, `t = 8` for hitting vs non-hitting chains, quantifying what fraction of non-hitting chains are certified dead by `F`-band cut / width-1 filtering alone.
- **Frozen decision rule (Q4):** Shared/batched `Λ^-1` boundary acquisition is *promising* only if its total charged boundary-acquisition work (`B_wave` for M1, or `S_sq + Q_sq` for M2) is `≤ 6.0M` (`≤ 0.50×` `v4d`'s `11,996,922` steps, leaving headroom for shared word spelling separately). Otherwise record a scoped obstruction pinpointing exact piece-count / occupancy behavior and residual word-spelling obligation.

## Finite budget and outputs

- **Budget:** Within the current 3-hour lease, this container only; zero workstation runs, zero timing benchmarks, zero spending, zero root/production file edits.
- **Outputs:**
  - Standalone `#![forbid(unsafe_code)]` Rust crate under `research/permutation-product-probes/bwt-direct-return-boundaries/` (public `mibz2` API only; `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` clean).
  - Standalone Python 3 (stdlib-only) exhaustive checker & obstruction finder `check_theorems.py`.
  - Append-only `INVESTIGATION.md`, `findings.tsv`, raw per-block TSVs and `data/SHA256SUMS`.
  - Product/obstruction receipt `frontier/atlas/products/2026-12-06-bwt-direct-return-boundaries.md` and one concise delta in `frontier/deltas/`.
