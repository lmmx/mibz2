# Registration: Complementary `K`-interval `k`-gram unions for `d`-balanced labelled return bands — exact `U_1` monotonicity dichotomy and sparse tail elimination

Frozen on 30 November 2026, before any finite enumeration or real-block measurement. Claim `permutation-product-discovery`.

## Why this question (and why timing-free here)

The [sparse-limits receipt](../../../frontier/atlas/products/2026-11-30-return-band-sparse-limits.md) established two facts on `wikidata.bz2` (`233` primary blocks / `116` held-out blocks):

1. Single contiguous `k`-gram BWT intervals (`top_2gram`: `4.75 M` held-out visits; `top_3gram`: `2.83 M` held-out visits) match `F1a`/`F1b` visit counts inside compact `d = 2` balanced band tables (`tot4 = 35.40–37.70 MB` held-out, smaller than `F1b`'s `47.25 MB`), while RePair anchor sets shatter band contiguity (`B_bal / m = 0.738–0.998`, OBSTRUCTION).
2. However, single-interval `top_2gram`/`top_3gram` carry a large cold 1-use dictionary tail: `U_1 = 29.75–35.21 MB` (`14.19–16.79%` of `n`) visited on `7.42–12.14%` of steps (vs `F1a`'s `U_1 = 0.61% n`, `1.36%` 1-use visits and `F1b`'s `U_1 = 5.23% n`, `3.36%` 1-use visits). Both naive fixes failed: `top2_2gram` picked two co-occurring hot 2-grams (nearly doubling visits `9.59M -> 16.55M` while cutting `U_1` only `29.75 -> 22.92 MB`), and interior length-capping (`top_2gram_cap16`) exploded contiguous components (`a: 450 -> 1,207,258`), doubling `B_bal` and worsening `tot8` (`73.74 -> 93.75 MB`).

This checkout runs on a 2-vCPU VM under heavy concurrent swarm load (`load average ~42`), so wall-time consumer benchmarking remains deferred to an uncontended machine. Instead, this contribution answers the exact timing-free mathematical and structural question left open by `return-band-sparse-limits`:

> **Can a small complementary union of `K <= 32` contiguous `k`-gram BWT intervals (`A = {orig_ptr} ∪ ⋃_{i=1}^K I(w_i)`), selected specifically to fragment the `1`-use return-word tail rather than picking globally frequent co-occurring `k`-grams or scattering interior anchors, simultaneously keep `F1a`-class visit counts (`vis/n <= 0.055`), collapse the cold `1`-use tail (`U_1/n <= 10%`, `1use_v <= 6%`), preserve bounded `d = 2` balanced contiguity (`a <= K + 2`, `B_bal <= 0.20 r`, `ff/vis <= 1.2`), and strictly shrink total bytes below `top_3gram` — and does a train-frozen `K`-gram vocabulary transfer to held-out blocks with zero per-block search?**

## Part A — Exact theorems and finite falsifiers (frozen before finite check)

Let `FL` be any single-cycle BWT forward permutation on `[0, n)` with `r` maximal `L`-runs, source labelling `F[x] = L[FL[x]]`, and nonempty anchor set `A ⊆ [0, n)` containing `orig_ptr`. Recall from `return-band-alignment` and `return-band-sparse-limits`: `B(A) = a(A) + d_reach(A) + e_reach(A)`, `e_reach(A) <= 2 · a(A)`, `L_1(A) + U_1(A) + R_emit(A) = n`, and `dict_bytes(A) = U_1(A) + U_{>=2}(A)`.

### Mathematical claims

1. **Claim 1 (Prefix-free `K`-interval disjointness and component/boundary bound):** For any finite nonempty set `W = {w_1, ..., w_K}` of `K >= 1` nonempty substrings (of arbitrary mixed lengths `k_i >= 1`), reducing `W` to its minimal prefix-free antichain `W_min` (discarding any `w_j` having a proper prefix in `W`, `|W_min| = K' <= K`) yields the identical anchor union `⋃_{w ∈ W} I(w) = ⋃_{w ∈ W_min} I(w)` as a union of `K'` pairwise disjoint contiguous BWT intervals. Consequently, `A(W) = {orig_ptr} ∪ ⋃_{w ∈ W} I(w)` always satisfies:
   - `a(A(W)) <= K' + 1 <= K + 1`,
   - `e_reach(A(W)) <= 2 · a(A(W)) <= 2(K' + 1)`, and
   - `|A(W)| <= 1 + ∑_{w ∈ W_min} |I(w)|` (with equality iff `orig_ptr ∉ ⋃_{w ∈ W_min} I(w)`).
2. **Claim 2 (Unconditional `1`-gram `U_1` and `dict_bytes` monotonicity):** For every single-cycle BWT of length `n`, every nonempty anchor set `A_1 ⊆ [0, n)` (containing `orig_ptr`), and every `1`-gram (byte) `c ∈ Σ` with BWT interval `I(c) = { x : F[x] == c }`:
   - `U_1(A_1 ∪ I(c)) <= U_1(A_1)`, and
   - `dict_bytes(A_1 ∪ I(c)) <= dict_bytes(A_1)`.
   *(Proof: Every return word `W` of `A_1` begins at an anchor in `A_1` and contains no anchor of `A_1` at interior offsets `1 <= j < |W|`. Adding `I(c)` anchors interior offset `j` iff `W[j] == c`, which depends solely on the string `W` and is independent of external context. Hence every copy of `W` in the return-word multiset `M(A_1)` splits identically into subwords `f_c(W) = (W^{(1)}, ..., W^{(t)})` with `∑_i |W^{(i)}| = |W|`. Each distinct multi-byte word `W` of `A_1` contributes at most `|W|` distinct multi-byte bytes to `dict_bytes(A_1 ∪ I(c))`, proving `dict_bytes(A_1 ∪ I(c)) <= dict_bytes(A_1)`. Moreover, any word with multiplicity `>= 2` in `M(A_1)` produces only subwords of multiplicity `>= 2` in `M(A_1 ∪ I(c))`, so every `1`-use word in `M(A_1 ∪ I(c))` comes solely from splitting `1`-use words of `M(A_1)`, proving `U_1(A_1 ∪ I(c)) <= U_1(A_1)`.)*
3. **Claim 3 (Context-dependent non-monotonicity of `U_1` and `dict_bytes` for `k >= 2`):** In contrast to `k = 1`, adding a `k`-gram BWT interval `I(w)` with `k >= 2` inspects bytes beyond the right boundary of a return word `W` at offsets `j > |W| - k`. Two identical occurrences of a reused (`freq = 2`) word `W` followed by different successor words can therefore split differently, causing one copy to remain unsplit at `freq = 1` while the other splits into new `1`-use pieces. Hence there exist single-cycle BWTs, `k`-gram anchor sets `A_1 = I(u) ∪ {orig_ptr}`, and `2`-grams `w` for which BOTH `U_1(A_1 ∪ I(w)) > U_1(A_1)` and `dict_bytes(A_1 ∪ I(w)) > dict_bytes(A_1)` strictly increase.

### Finite falsifier (Part A)

- **Claim 1:** Exhaustively verify antichain reduction, pairwise interval disjointness, `a(A) <= K' + 1`, `e_reach(A) <= 2(K' + 1)`, and exact `B_0 == a + d_reach + e_reach` across all `2`-sets and `3`-sets of occurring `{1, 2, 3}`-grams on all single-cycle binary BWTs `n = 2..=8` and ternary BWTs `n = 2..=5`. Zero violations allowed.
- **Claim 2:** Exhaustively verify `U_1(A_1 ∪ I(c)) <= U_1(A_1)` and `dict_bytes(A_1 ∪ I(c)) <= dict_bytes(A_1)` across:
  - all single-cycle binary BWTs `n = 2..=7` × all nonempty `A_1 ∋ orig_ptr` × all `c ∈ {0, 1}`;
  - all single-cycle ternary BWTs `n = 2..=5` × all nonempty `A_1 ∋ orig_ptr` × all `c ∈ {0, 1, 2}`;
  - all single-cycle binary BWTs `n = 8` and ternary `n = 6` × all occurring `{1, 2, 3}`-gram intervals `A_1 = I(u) ∪ {orig_ptr}` × all `c`;
  - `500` deterministic seeded random/structured single-cycle BWTs (`n ∈ {50, 200}`, alphabet `4` and `16`) × `5` anchor sets each × all occurring `c`.
  Zero violations allowed.
- **Claim 3:** Exhaustively search single-cycle binary BWTs `n = 2..=12` and ternary BWTs `n = 2..=8` for the minimal `n` witness where `A_1 = I(u) ∪ {orig_ptr}` and `A_2 = A_1 ∪ I(w)` (`|w| = 2`) strictly increases `U_1` and/or `dict_bytes`, printing the full explicit witness (`s`, `L`, `F`, `FL`, `u`, `w`, return words before and after).

## Part B — Real-block complementary `K`-interval `k`-gram union census

**Corpus and splits:** `corpora/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (rebuilt via `bench/wikidata.py build` from `origin/bench-data`; `431` blocks total). Primary population: the `233` blocks with `1/64 <= r/n < 0.21` (`n = 209,697,662`, `r = 15,141,602`). Train/held-out split (matching `ideal-permutation-structures` and `return-band-sparse-limits`): train = first `117` primary blocks (`0..117`), held-out = last `116` primary blocks (`117..233`, `n = 104,398,845`, `r = 7,508,693`).

### Deterministic complementary interval selection rule (frozen before data)

At each greedy step `t = 1..K_max`, given the current anchor mask `A` (with `orig_ptr ∈ A`):
1. Compute the exact return words of `A` and identify all `1`-use multi-byte return words (`freq(W) == 1`, `|W| >= 2`).
2. For each `1`-use return word `W` of length `L >= 2`, trace its interior BWT rows `y_1, ..., y_{L-1}` (the `L - 1` non-anchor steps `FL^j[x]` for `1 <= j < L`).
3. For every candidate `k`-gram `w` in the allowed length set (`{1, 2, 3}` for mixed; `{1}` for 1-gram-only) occurring at one or more interior rows `y_j` of `W` (reading `(F[y_j], F[FL[y_j]], ...)` directly from the BWT so right-boundary `k`-grams match `I(w)` exactly), compute the exact split fragmentation reduction of `W`:
   $$\text{frag\_gain}(W, w) = L - \max\bigl(j_1,\ j_2 - j_1,\ \dots,\ L - j_t\bigr)$$
   where `1 <= j_1 < j_2 < ... < j_t < L` are all interior offsets of `W` whose row belongs to `I(w)`.
4. Sum `frag_gain(w) = ∑_{W ∈ U_1(A)} frag_gain(W, w)` across all `1`-use words, and compute the exact added visits `Δm(w) = |I(w) \ A|`.
5. Score every candidate with `Δm(w) > 0` by the exact Lagrangian net gain:
   $$\text{score}_\lambda(w) = \text{frag\_gain}(w) - \lambda \cdot \Delta m(w).$$
   Select the deterministic winner `w* = argmax_{score > 0} score_λ(w)` (breaking ties by larger `frag_gain`, then smaller `Δm`, then shorter `k`, then lexicographically smallest `w`). If no candidate has `score_λ(w) > 0`, stop early. Otherwise set `A <- A ∪ I(w*)` and continue to step `t + 1`.

*(For the train-frozen global vocabulary `frozen_mix_l32_k8` / `frozen_mix_l32_k16`: initialize every train block `0..117` with the single 3-gram `w_0` maximizing total occurrences summed over the `117` train blocks, then run the exact same greedy Lagrangian loop at `λ = 32` for `K = 8` and `K = 16` steps summing `frag_gain(w)` and `Δm(w)` across all `117` train blocks. Freeze the resulting `(w_0, w_1, ..., w_K)` strings and apply them verbatim to all `431` blocks with zero per-block search.)*

### Cells evaluated (all `d = 2` balanced; `d = inf` base also verified for exactness & continuity)

1. **Continuity controls (2):**
   - `top_2gram` (`d = 2`): exact match to `return-band-sparse-limits`.
   - `top_3gram` (`d = 2`): exact match to `return-band-sparse-limits`.
2. **Q1 decision-bearing per-block complementary cells (8, all `d = 2`):**
   - Mixed `k ∈ {1, 2, 3}` from `top_3gram`: `t3_mix_l64_k8`, `t3_mix_l32_k8`, `t3_mix_l32_k16`, `t3_mix_l16_k16`, `t3_mix_l16_k32`.
   - Pure `1`-gram `k = 1` from `top_3gram` (Theorem 2 monotone): `t3_1g_l32_k8`, `t3_1g_l16_k16`.
   - Mixed `k ∈ {1, 2, 3}` from `top_2gram`: `t2_mix_l32_k16`.
3. **Q2 decision-bearing train-frozen global cells (2, all `d = 2`, evaluated on held-out `116` blocks with zero per-block search):**
   - `frozen_mix_l32_k8` (`w_0` + up to `8` train-selected intervals),
   - `frozen_mix_l32_k16` (`w_0` + up to `16` train-selected intervals).

**Full byte accounting (identical to `return-band-balancing` and `return-band-sparse-limits`, zero uncharged metadata):**
- `band16 = 16 · B_bal`, `edges4 = 4 · m`, `dict = dict_bytes`, `dir4 = 4 · (W_dist + blocks)`, `dir8 = 8 · W_dist`, `tot4 = 16 · B_bal + dict + dir4`, `tot8 = 16 · B_bal + dict + dir8`, `edge_tot8 = 4 · m + dict + dir8`.
- Plus `K_used` (actual intervals added), `a`, `d_reach`, `e_reach`, `visits = m`, `vis/n`, `ff/vis`, `ff_max`, `U_1`, `U_1 / n`, `1use_v` (fraction of visits hitting 1-use words), `lit_v`, `reused_dict_bytes` (`U_{>=2}`), and per-block median `tot4` / `tot8` in KiB.
- Also record the exact number of `k >= 2` greedy steps on real Wikidata blocks where `U_1` or `dict_bytes` strictly increased (real-world incidence of Claim 3), and verify `0` increases on all `t3_1g_*` steps (real-world check of Claim 2).

## Exactness and invariant gates (VOID if any fails)

On every one of the 431 blocks × all 12 families (`5,172` balanced cells + `5,172` base checks):
1. Actual `d = 2` band walk from `orig_ptr` reproduces `mibz2::bwt::walk` byte for byte;
2. `B_0 == a + d_reach + e_reach`, `a <= K_used + 2` (seed + up to `K_used` added + `orig_ptr`), and `e_reach <= 2 · a`;
3. `c_max <= 4`, `ff_max <= 4`, `S_final <= S_0 <= B_0 - a`, `T <= max(0, floor(S_0/2) - 1)`, and exact `dict_bytes`/`distinct_words` invariance across `d`;
4. Exact conservation `L_1 + U_1 + R_emit == n` on every block and cell;
5. Zero `U_1` or `dict_bytes` increases on any step of `t3_1g_l32_k8` and `t3_1g_l16_k16` across all 431 blocks (Claim 2);
6. Continuity controls (`top_2gram`, `top_3gram`) reproduce `return-band-sparse-limits` (`m`, `B_0`, `B_bal`, `U_1`, `tot4`, `tot8`) identically on all 233 primary and 116 held-out blocks.

## Decision rules (frozen before data)

- **Question 1 — Per-block complementary `K`-interval tail elimination (8 decision-bearing cells at `d = 2`):**
  - **PASS (Compact low-tail multi-interval balanced band witness):** At least one of the 8 per-block decision-bearing cells satisfies ALL FIVE criteria simultaneously on **both** the `233` primary blocks and the `116` held-out blocks:
    1. `visits / n <= 0.055`;
    2. `U_1 / n <= 0.10` (`<= 10.0%` of raw output) AND `1use_v <= 0.06` (`<= 6.0%` of visits);
    3. `B_bal <= 0.20 · r` AND `ff/vis <= 1.2` (`ff_max <= 4`);
    4. `tot4 < top_3gram.tot4` AND `tot8 < top_3gram.tot8` (strictly smaller total representation than `top_3gram`);
    5. `a <= K_max + 2` on every block (zero contiguity shattering).
  - **OBSTRUCTION (Conserved `U_1`-vs-visits frontier for contiguous `K`-interval unions):** No per-block decision-bearing cell satisfies all five criteria simultaneously. Report the complete Pareto table `(K_used, vis/n, U_1/n, 1use_v, B_bal/r, tot4, tot8, ff/vis)` and the exact failing criterion on every cell.

- **Question 2 — Train-to-held-out zero-search transfer (`frozen_mix_l32_k8`, `frozen_mix_l32_k16` on `116` held-out blocks):**
  - **PASS (Transferable fixed `k`-gram vocabulary):** At least one train-frozen cell satisfies Criteria 1–5 on the `116` held-out blocks with zero per-block search, OR retains `>= 80%` of the matched per-block cell's `U_1` reduction (`top_3gram.U_1 - cell.U_1`) while satisfying `tot4 < top_3gram.tot4` and `vis/n <= 0.055`.
  - **FAIL (Per-block selection required):** Neither train-frozen cell meets the transfer threshold on the `116` held-out blocks.

## Out of scope

No timings, no consumer wall-time benchmark (deferred to an uncontended machine), no constructor cost claim, no workstation run, no `src/` edits, and no edit to `frontier/atlas/catalog.json` (`permutation-atlas-valuation` owns import).
