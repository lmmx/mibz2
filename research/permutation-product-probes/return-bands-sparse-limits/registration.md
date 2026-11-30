# Registration: Sparse-regime limits of `d`-balanced labelled return bands — nested-anchor non-monotonicity, `k`-gram BWT intervals, and exact band decomposition of `F1a`/`F1b`

Frozen on 30 November 2026, before any enumeration or block was read. Claim `permutation-product-discovery`.

## Why this question (and why timing-free here)

The [d-balancing receipt](../../../frontier/atlas/products/2026-11-30-return-band-balancing.md) proved that Nishimoto–Tabei `d`-balancing collapses fast-forward navigation on `fbucket_top1` and `prefix_12pct` (`ff/vis: 35–41 -> 0.82–1.55`, `ff_max <= 2d`) while keeping full bytes compact (`tot4 = 61.9–68.5 MB`, `~232–250 KiB/block` in L2), and named two unresolved structural limitations alongside the prebuilt consumer timing question:

1. **No visit contraction over Open:** `fbucket_top1` (`31.57 M` visits, `m/n = 0.151`) and `prefix_12pct` (`26.21 M`, `m/n = 0.125`) stay at `1.0–1.2×` of `l_le_16`'s visits (`26.57 M`), vs `3.5–5.6×` more visits than `F1a`/`F1b` (`4.53 M` / `2.78 M` on the 116 held-out blocks).
2. **One-use dictionary bloat:** `78.5–78.7%` of `dict_bytes` (`17.6–19.2 MB`) are 1-use words visited on only `1.85–2.46%` of steps.

This checkout runs on a 2-vCPU VM under heavy concurrent swarm load (`load average ~35`, `17+` runnable processes), where warm L2 vs cold L3 consumer timings would be invalidated by preemption and cache eviction. Rather than produce contaminated timings, this contribution resolves the exact timing-free mathematical and structural bridge between the two halves of the permutation atlas:

1. **Question 1 (Sparse low-visit `d`-balanced BWT intervals):** Can sparser contiguous BWT intervals (`prefix_p` for `p ∈ {6.25%, 4%, 2.5%, 1.56%}`), exact frequent `k`-gram BWT suffix-range intervals (`top_2gram`, `top_3gram`, `top2_2gram`), or 16-byte length-capped sparse intervals enter the `F1a`/`F1b` low-visit regime (`visits <= 0.06 · n`) while keeping `B_bal <= 0.25 · r`, `ff/vis <= 2.0`, `tot8 <= 113.77 MB`, and non-transcript one-use dictionary bytes (`U_1 <= 0.25 · n`)? Or do sparse BWT intervals hit a quantitative one-use transcript wall?
2. **Question 2 (Exact band compressibility of `F1a` and `F1b`):** What is the exact BWT band decomposition (`B_0 = a + d_reach + e_reach`) and `d = 2` balanced size of the actual RePair phrase-contracted anchor sets `A_F1a` and `A_F1b`? Do `F1a`/`F1b` compress into compact `d`-balanced band tables (`16 · B_bal <= 4 · m`), or do their phrase-aligned anchors shatter band contiguity (`16 · B_bal > 4 · m`), establishing an exact structural separation between contiguous BWT-interval return bands and RePair phrase-contracted return maps?

## Part A — Exact theorems and finite falsifiers (frozen before finite check)

Let `FL` be any BWT forward permutation on `[0, n)` with `r` maximal `L`-runs (`d = r - 1` FL-run boundaries), source labelling `F[x] = L[FL[x]]`, and nonempty anchor sets `A_2 ⊆ A_1 ⊆ [0, n)`. Recall the exact BWT band identity (`return-band-alignment`): `B(A) = a(A) + d_reach(A) + e_reach(A)`.

### Mathematical claims

1. **Claim 1a (`L`-run union monotonicity of `d_reach`):** If `A_1` is a union of maximal `L`-runs (i.e. `L[u - 1] == L[u]` implies `u - 1 ∈ A_1 <=> u ∈ A_1`), then for every nonempty `A_2 ⊆ A_1`, `D_reach(A_2) ⊆ D_reach(A_1)` and hence `d_reach(A_2) <= d_reach(A_1)`. *(Proof sketch: if `u ∈ D_reach(A_2)` reaches `A_2 × A_2 ⊆ A_1 × A_1` at step `t >= 0` with `L[u_s - 1] == L[u_s]` for all `0 <= s < t`, let `s* <= t` be the first step where `{u_{s*} - 1, u_{s*}} ∩ A_1 != ∅`. If `s* = t` both lie in `A_1`; if `s* < t`, `L[u_{s*} - 1] == L[u_{s*}]` forces both to lie in `A_1` because `A_1` is an `L`-run union. Thus `u` reaches `A_1 × A_1` without hitting any mixed boundary of `A_1`, so `u ∈ D_reach(A_1)`.)* Note: `B(A_2)` may still exceed `B(A_1)` via `a(A_2)` or `e_reach(A_2)`.
2. **Claim 1b (General non-monotonicity of `d_reach` and `B` under anchor coarsening):** When `A_1` is not a union of maximal `L`-runs, removing anchors (`A_2 ⊂ A_1`) can unblock a backward `LF`-orbit previously stopped by a mixed boundary of `A_1`, yielding strictly `d_reach(A_2) > d_reach(A_1)` and `B(A_2) > B(A_1)` even when both `A_2 ⊂ A_1` are single contiguous intervals (`a(A_1) = a(A_2) = 1`).
3. **Claim 1c (Unconditional `e_reach` component bound):** Every anchor set `A` with `a(A)` maximal contiguous intervals has at most `2 · a(A)` mixed boundaries, and each mixed boundary contributes at most `1` to `e_reach(A)`, so `e_reach(A) <= 2 · a(A)`.
4. **Claim 2a (Contiguous `k`-gram BWT interval property):** For every `k >= 1` and every `k`-byte substring `w` occurring `m >= 1` times in the cyclic text, `I(w) = { x ∈ [0, n) : (F[x], F[FL[x]], ..., F[FL^{k-1}[x]]) = w }` is a single contiguous interval `[lo(w), hi(w))` of length `m`. Therefore `A = I(w) ∪ {orig_ptr}` always satisfies `a(A) <= 2` and `e_reach(A) <= 4`.
5. **Claim 2b (Exact return-word conservation):** On any single-cycle BWT of length `n` with nonempty anchor set `A`, every visit `x ∈ A` emits either a 1-byte literal (counted in `L_1(A)`), a 1-use multi-byte word (`|w| >= 2, freq == 1`, total bytes `U_1(A)`), or a reused multi-byte word (`|w| >= 2, freq >= 2`, total emitted bytes `R_emit(A)` and distinct payload `U_{>=2}(A)`), satisfying the exact identities `L_1(A) + U_1(A) + R_emit(A) = n` and `dict_bytes(A) = U_1(A) + U_{>=2}(A)`.

### Finite falsifier (Part A)

- **Claim 1a:** Exhaustively test every nested pair `(A_1, A_2)` with `A_1` a union of maximal `L`-runs and nonempty `A_2 ⊆ A_1` across all binary BWTs `n = 1..=6` and all ternary BWTs `n = 1..=5`, plus all `L`-run unions `A_1` × all contiguous intervals `A_2 ⊆ A_1` across all binary BWTs `n = 7..=8` and ternary BWTs `n = 6`. Zero violations allowed.
- **Claim 1b:** Exhaustively search binary BWTs `n = 1..=8` and ternary BWTs `n = 1..=6` for nested single contiguous intervals `A_2 ⊂ A_1` (`a(A_1) = a(A_2) = 1`) with `d_reach(A_2) > d_reach(A_1)` and `B(A_2) > B(A_1)`, reporting the exact minimal `n` counterexample (and verifying whether any exists on `n <= 8` binary / `n <= 6` ternary, and if not, testing deterministic larger BWTs).
- **Claims 1c, 2a, 2b:** Exhaustively verify `e_reach(A) <= 2 · a(A)` and exact conservation `L_1 + U_1 + R_emit == n` (on single-cycle BWTs) over all `86,870` binary `(BWT, A)` (`n = 1..=8`) and all `54,894` ternary `(BWT, A)` (`n = 1..=6`), and verify `I(w)` contiguity + `a <= 2` + `e_reach <= 4` for every occurring `k`-gram (`k ∈ {1, 2, 3}`) across all binary strings `n = 1..=8` and ternary strings `n = 1..=6`.

## Part B — Real-block sparse-regime and `F1a`/`F1b` band census

**Corpus and splits:** `corpora/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (rebuilt via `bench/wikidata.py build` from `origin/bench-data`; `431` blocks total). Primary population: the `233` blocks with `1/64 <= r/n < 0.21` (matching `return-band-census`, `return-band-alignment`, and `return-band-balancing`). Held-out subset: the last `116` of the `233` primary blocks (matching `ideal-permutation-structures` and `frontier/atlas/catalog.json`), reported separately alongside the `233`-block primary totals for 1-to-1 comparison with `F1a`/`F1b`. No parameters are fitted to data.

**Families (every family includes `orig_ptr`; `d = inf` unbalanced and `d = 2` balanced measured for every family except control `l_le_16` which runs at `d = inf`):**

1. **Continuity controls (3):**
   - `l_le_16` (`d = inf`): reproduces `m = 26,567,581`, `B = 14,438,638`, `4m + dict = 113.77 MB` (`ctrl_legacy`).
   - `fbucket_top1` (`d = inf, 2`): reproduces `B_0 = 1,862,661`, `B_bal(d=2) = 2,461,756`, `tot8 = 69.88 MB`, `ff/vis = 0.8821`.
   - `prefix_12pct` (`d = inf, 2`): reproduces `B_0 = 2,080,164`, `B_bal(d=2) = 2,648,185`, `tot8 = 72.21 MB`, `ff/vis = 0.8175`.
2. **Sparser contiguous `prefix_p` intervals (`d = inf, 2`; Q1 decision-bearing at `d = 2`):**
   - `prefix_6pct` (`0..n/16`), `prefix_4pct` (`0..n/25`), `prefix_2p5pct` (`0..n/40`), `prefix_1p5pct` (`0..n/64`).
3. **Exact frequent `k`-gram BWT suffix intervals (`d = inf, 2`; Q1 decision-bearing at `d = 2`):**
   - `top_2gram`: single largest 2-gram interval `I(c_0, c_1)` in the block (ties broken by lowest `(c_0, c_1)`).
   - `top_3gram`: single largest 3-gram interval `I(c_0, c_1, c_2)` in the block (ties broken by lowest `(c_0, c_1, c_2)`).
   - `top2_2gram`: union of the 2 largest distinct 2-gram intervals in the block (ties broken by lowest `(c_0, c_1)`).
4. **16-byte length-capped sparse BWT intervals (`d = inf, 2`):**
   - `top_2gram_cap16` (Q1 decision-bearing at `d = 2`): start from `top_2gram ∪ {orig_ptr}`, then along every anchor's forward return orbit of length `> 16`, add an anchor at steps `16, 32, ...` so every emitted word has length `<= 16`.
   - `fbucket_top1_cap16` (diagnostic companion): same 16-byte cap on `fbucket_top1 ∪ {orig_ptr}`.
5. **Actual `F1a` and `F1b` RePair anchor sets (`d = inf, 2`; Q2 decision-bearing at `d = 2`):**
   - `f1a_repair_inl16`: exact greedy RePair contraction (`tau = 2`, `max_word_len = 16`) on the block's `l_le_16` return graph preserving `orig_ptr` (matching `examples/ideal_permutation_structures.rs` `build_f1_repair`), extracting surviving original BWT rows `A_F1a`.
   - `f1b_repair_unb`: exact greedy RePair contraction (`tau = 2`, unbounded word length) on `l_le_16` preserving `orig_ptr`, extracting `A_F1b`.

**Full byte accounting (identical to `return-band-balancing`, zero uncharged metadata):**
- `band16 = 16 · B_bal`, `edges4 = 4 · m`, `dict = dict_bytes` (distinct words `|w| >= 2`), `dir4 = 4 · (W_dist + blocks)`, `dir8 = 8 · W_dist`, `tot4 = 16 · B_bal + dict + dir4`, `tot8 = 16 · B_bal + dict + dir8`, `edge_tot8 = 4 · m + dict + dir8`.
- Exact decomposition & transcript diagnostics: `a`, `d_reach`, `e_reach`, `visits = m`, `ff/vis`, `ff_max`, `U_1` (`one_use_dict_bytes`), `U_1 / n`, `U_1 / dict`, `L_1 / visits`, `reused_dict_bytes` (`U_{>=2}`), and per-block median `tot4` / `tot8` in KiB.

## Exactness and invariant gates (VOID if any fails)

On every one of the 431 blocks × all 27 `(family, d)` cells (`11,637` cells):
1. Actual band walk from `orig_ptr` reproduces `mibz2::bwt::walk` byte for byte;
2. `B_0 == a + d_reach + e_reach` (independent backward `LF`-orbit check) and `e_reach <= 2 · a`;
3. `top_2gram` and `top_3gram` satisfy `a <= 2` and `e_reach <= 4`;
4. Every `d = 2` balanced table satisfies `c_max <= 4`, `ff_max <= 4`, `S_final <= S_0 <= B_0 - a`, `T <= max(0, S_0 / 2 - 1)`, and exact `dict_bytes`/`distinct_words` invariance vs `d = inf`;
5. Exact conservation `L_1 + U_1 + R_emit == n` holds on every block and cell;
6. Continuity controls reproduce `return-band-balancing` exactly on the 233 primary blocks.

## Decision rules (233 primary blocks, summed over blocks; frozen before data)

- **Question 1 — Low-visit sparse `d`-balanced BWT intervals** (8 decision-bearing cells at `d = 2`: `prefix_6pct`, `prefix_4pct`, `prefix_2p5pct`, `prefix_1p5pct`, `top_2gram`, `top_3gram`, `top2_2gram`, `top_2gram_cap16`):
  - **PASS (low-visit balanced band witness):** at least one cell satisfies all four criteria simultaneously:
    1. `visits <= 0.06 · n` (`<= 12,581,859`);
    2. `ff/vis <= 2.0` and `ff_max <= 4`;
    3. `B_bal <= 0.25 · r` (`<= 3,785,400`) and `tot8 <= 113.77 MB` (`ctrl_legacy`);
    4. `U_1 <= 0.25 · n` (`<= 52.42 MB`, bounding one-use transcript bytes to at most 25% of raw output).
  - **OBSTRUCTION (transcript-vs-visits wall for sparse BWT intervals):** no decision-bearing cell satisfies all four criteria. Record the exact empirical Pareto frontier `(visits/n, U_1/n, B_bal/r, tot8, ff/vis)` and which exact criterion fails on every cell.

- **Question 2 — Band compressibility of `F1a` and `F1b`** (2 decision-bearing cells at `d = 2`: `f1a_repair_inl16`, `f1b_repair_unb`):
  - **PASS (contracted-band unification):** `f1a_repair_inl16` or `f1b_repair_unb` achieves `16 · B_bal <= 4 · m` (equivalently `B_bal <= m / 4`), `B_bal <= 0.25 · r`, and `ff/vis <= 2.0`.
  - **OBSTRUCTION (band-vs-contraction separation):** `16 · B_bal > 4 · m` for both `f1a_repair_inl16` and `f1b_repair_unb`, proving that RePair phrase-contracted anchor sets shatter band contiguity and require row-indexed `4 B/anchor` edges rather than `16 B` return bands.

## Out of scope

No timings, no consumer wall-time benchmark (deferred to an uncontended machine), no constructor cost claim, no workstation run, no `src/` edits, and no edit to `frontier/atlas/catalog.json` (`permutation-atlas-valuation` owns import).
