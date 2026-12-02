# Registration: Nishimoto–Tabei `d`-balancing and full word-directory accounting on labelled first-return bands

Frozen on 30 November 2026, before any enumeration or block was read. Claim `permutation-product-discovery`. Directly tests the smallest distinct next question left by [the anchor-alignment receipt](../../../frontier/atlas/products/2026-11-30-return-band-alignment.md):

> Apply Nishimoto–Tabei `d`-balancing (splitting any band whose image spans `> 2d` destination bands, for `d ∈ {2, 4, 8}`) to `fbucket_top1`, `prefix_12pct`, and `all_rows`, charging full word-directory bytes (`dict + offset/len table`) alongside `16·B_balanced`. Does `d`-balancing cut `ff/vis` from `35–41` down to `<= 2` (`ff_max <= 2d`) while keeping `B_balanced << r` and total representation below `113.77 MB`? Only a PASS on balanced navigation and full dictionary+index bytes justifies a prebuilt consumer benchmark.

## Part A — Exact `d`-balancing theorem for arbitrary labelled first-return interval bijections (frozen before finite check)

Let `p` be any permutation on `[0, n)`, `L: [0, n) -> Σ` any source labelling, and `A ⊆ [0, n)` any nonempty anchor set of size `m = |A|` with `a(A)` maximal contiguous anchor intervals. Let `R: A -> A` be the induced first-return bijection on `A` and `W(x)` the emitted return word for each `x ∈ A`.

Let `I_0, ..., I_{B_0 - 1}` be the `B_0` maximal contiguous labelled first-return bands partitioning `A` (`I_j = [s_j, s_j + w_j) ⊆ A`, constant displacement `delta_j = R(x) - x`, constant word `W_j`). Because `R` is a bijection on `A` and each `I_j` is a contiguous interval of original rows on which `R(x) = x + delta_j`, the image intervals `J_j = [s_j + delta_j, s_j + delta_j + w_j) ⊆ A` are pairwise disjoint contiguous sub-intervals of `A` whose union is `A`.

For any current band partition `{I_j}` with images `{J_j = [L_j, R_j)}`, define:
- `c(J_j) = |{ b : s_b ∈ (L_j, R_j) }|`, the number of input-band left endpoints strictly inside `J_j`;
- `S = sum_j c(J_j)`, with initial value `S_0`.

Because input bands partition `A` and `J_j ⊆ A` is contiguous, the number of input bands intersecting `J_j` is `span(J_j) = 1 + c(J_j)`, and the worst-case fast-forward step count from any anchor in `I_j` (starting at `dst_band[j]`, the band containing `L_j`) is **exactly `c(J_j)`**. Every input-band start lies in at most one open `(L_j, R_j)`, and none of the `a(A)` component starts of `A` lies strictly inside any `J_j`, so `S_0 <= B_0 - a(A)`.

**Balancing rule (for any integer `d >= 1`):** While any band `I_j` satisfies `c(J_j) >= 2d + 1` (equivalently `span(J_j) > 2d + 1`, worst-case `ff > 2d`), let `q_1 < q_2 < ... < q_c` be the input-band left endpoints strictly inside `(L_j, R_j)`. Split `I_j` at `p = q_{d+1} - delta_j ∈ (s_j, s_j + w_j)` into `[s_j, p)` and `[p, s_j + w_j)`, both inheriting `(delta_j, W_j)`, splitting `J_j` at `q_{d+1}` into `J_left = [L_j, q_{d+1})` and `J_right = [q_{d+1}, R_j)`.

**Mathematical claims (frozen before finite check):**
1. **Non-increasing interior-start sum:** On every split, `q_{d+1}` becomes an output-interval left endpoint (leaving `S`, `-1`), and the new input-band start `p` lands strictly inside at most one open output interval (`+1`, or `0` if `p` is already an output start). Therefore `S <= S_0 <= B_0 - a(A)` at every step.
2. **Minimum child weight and exact termination bound:** Before a split, `c(J_j) >= 2d + 1 >= d`. After splitting at `q_{d+1}`, `c(J_left) >= d` and `c(J_right) >= c - d - 1 >= d`, and inserting `p` can only increase `c` of whichever output interval contains `p`. Therefore `N_{>= d} = |{j : c(J_j) >= d}|` increases by at least `+1` on every split (starting from `>= 1` before the first split). Since `d · N_{>= d} <= S <= S_0`, the algorithm terminates for any choice of split order in at most:
   - `T = 0` splits if `S_0 < 2d + 1`;
   - `T <= max(0, floor(S_0 / d) - 1)` splits in general;
   so `B_bal = B_0 + T <= B_0 + floor(S_0 / d) <= B_0 + floor((B_0 - a(A)) / d) <= B_0 · (1 + 1/d)`.
3. **Worst-case navigation bound:** At termination, `c(J_j) <= 2d` for every band, so `span(J_j) <= 2d + 1` and every query executes at most `2d` fast-forward steps (`ff_max <= 2d`).
4. **Exactness and dictionary invariance:** Splitting preserves `R(x)`, `W(x)` on every `x ∈ A`, preserves all cycles restricted to `A`, and creates zero new distinct words (`dict_bytes` and `distinct_words` are strictly invariant under `d`-balancing).
5. **Cascades and split-order sensitivity:** Report whether a single non-iterative pass suffices or whether splits can trigger cascades (pushing a previously light band `c <= 2d` over `>= 2d + 1`), and whether final `B_bal` can depend on split order (FIFO vs LIFO vs heaviest-first) while always obeying Claims 1–4.

**Finite falsifier (Part A):**
- All `86,870` binary `(BWT, A)` cases (`n = 1..=8`) and all `54,894` ternary `(BWT, A)` cases (`n = 1..=6`; `141,764` BWT cases total), tested for `d ∈ {1, 2}` under FIFO order;
- All `125,162` general `(p, L, A)` cases (`n = 1..=5`, every permutation, binary labelling, and nonempty anchor mask) at `d = 1` under FIFO, LIFO, and heaviest-first orders;
- `400` deterministic seeded general/multicycle permutations (`n ∈ {50, 200, 1000}`, fixed seed `20261130`) at `d ∈ {1, 2, 4, 8}` under FIFO, LIFO, and heaviest-first orders.
A single violation of Claims 1–4 falsifies the theorem. Also search for a minimal cascade witness and any split-order difference.

## Part B — Real-block `d`-balancing and full word-directory census

**Corpus and population:** `corpora/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`bench/wikidata.json`, rebuilt from `origin/bench-data`), all 431 blocks. Primary population: the 233 blocks with `1/64 <= r/n < 0.21` (matching `return-band-census` and `return-band-alignment`). No parameters are fitted to data.

**Families and balancing parameters (every family includes `orig_ptr`):**
- **Control (`l_le_16`, unbalanced):** reproduces `return-band-census` / `return-band-alignment` (`m = 26,567,581`, `B = 14,438,638`, `4m + dict = 113.77 MB`), and measures its exact `distinct_words`, `dir4`, and `dir8`.
- **Decision-bearing sparse candidates (`fbucket_top1`, `prefix_12pct`):** unbalanced (`d = inf`) plus `d`-balanced for `d ∈ {2, 4, 8}` (decision-bearing) and `d = 1` (reported endpoint for `ff_max <= 2`).
- **Dense move-structure endpoint (`all_rows`, reported separately, not judged as a contraction):** unbalanced (`d = inf`) plus `d`-balanced for `d ∈ {1, 2, 4, 8}`.

**Deterministic balancing order in Rust probe:** FIFO worklist over initial heavy bands (`c(J_j) >= 2d + 1`), re-enqueueing `L_right` and any output interval `J_m` strictly containing the new split point `p`. Standalone crate (`#![forbid(unsafe_code)]`, public `mibz2` API, no `src/` edits, no timings).

## Full byte accounting (zero uncharged metadata)

For every block and `(family, d)` cell:
- **Band table:** `16 · B_bal` bytes (`start: u32, dst_start: u32, dst_band: u32, word_id: u32`; plus `4 · blocks` sentinel bytes reported explicitly, `932 B` across 233 blocks).
- **Word payload:** `dict_bytes` = sum of lengths of all distinct emitted words of length `>= 2` across all anchors (1-byte words live inline in `word_id ∈ 0..256`).
- **Word directory:**
  - `dir4 = 4 · (W_dist + blocks)` bytes (packed `u32` offset array `offsets[0..=W_dist]` per block);
  - `dir8 = 8 · W_dist` bytes (explicit `(offset: u32, len: u32)` per distinct word).
- **Totals:**
  - `band16_dict = 16 · B_bal + dict_bytes` (continuity with `return-band-alignment`);
  - `total_dir4 = 16 · B_bal + dict_bytes + 4 · (W_dist + blocks)`;
  - `total_dir8 = 16 · B_bal + dict_bytes + 8 · W_dist`.
- **Control bars (`l_le_16`, primary 233 blocks):**
  - `ctrl_legacy = 4 · m + dict_bytes` (`= 113.77 MB`, the bar named in `return-band-alignment.md`);
  - `ctrl_dir4 = 4 · m + dict_bytes + 4 · (W_dist + blocks)`;
  - `ctrl_dir8 = 4 · m + dict_bytes + 8 · W_dist`.
- **Navigation and visit/transcript diagnostics:** `visits`, `ff_steps`, `ff/vis`, `ff_max`, `% visits with ff == 0`, `% visits with ff <= 2`, `one_use_dict_bytes`, `one_use_words`, `% visits emitting 1-byte literal`, `% visits emitting 1-use word`, per-block median/p95 `total_dir4` and `total_dir8` in KiB.

## Exactness and invariant gates (VOID if any fails)

On every one of the 431 blocks × all `(family, d)` cells (16 cells/block = 6,896 cells):
- Balanced band table partitions `A` exactly (`sum(width) == m`, disjoint, ascending `lo`);
- Every band has `c(J_j) <= 2d` verified by an independent `O(B)` two-pointer scan over the final sorted arrays;
- `T <= max(0, S_0 / d - 1)` whenever `S_0 >= 2d + 1` (`T == 0` otherwise), `S_final <= S_0`, and `B_bal <= B_0 + (B_0 - a) / d`;
- `dict_bytes` and `distinct_words` are identical across unbalanced and all `d`-balanced variants of the same `(block, family)`;
- Actual band walk from `orig_ptr` reproduces `mibz2::bwt::walk` byte for byte, with `ff_max <= 2d`;
- Primary `l_le_16`, `fbucket_top1` (`d = inf`), `prefix_12pct` (`d = inf`), and `all_rows` (`d = inf`) reproduce `return-band-alignment` exactly (`m = 26,567,581`, `B(l_le_16) = 14,438,638`, `B(fbucket_top1) = 1,862,661`, `B(prefix_12pct) = 2,080,164`, `B(all_rows) = 15,141,602`).

## Decision rule (primary population of 233 blocks, summed over blocks)

Decision-bearing sparse cells: `{fbucket_top1, prefix_12pct} × {d = 2, 4, 8}` (6 cells).

- **PASS (balanced sparse witness — justifies a prebuilt consumer benchmark):** at least one of the 6 decision-bearing sparse cells satisfies all four criteria:
  1. `ff/vis <= 2.0` and `ff_max <= 2d`;
  2. `B_bal <= 0.25 · r` and `16 · B_bal <= 4 · m`;
  3. `total_dir8 <= ctrl_legacy` (`16 · B_bal + dict_bytes + 8 · W_dist <= 113.77 MB`);
  4. `visits <= 0.50 · n`.
- **OBSTRUCTION (scoped to `d`-balanced `fbucket_top1` and `prefix_12pct` at `d ∈ {2, 4, 8}`):** no decision-bearing sparse cell satisfies all four criteria. Report each criterion individually (including `total_dir4`, `ctrl_dir8`, and `d = 1`).
- **`all_rows` (`d ∈ {1, 2, 4, 8}`):** reported separately as a dense move-structure endpoint diagnostic, never judged as a sparse contraction.

## Out of scope

No timings, no constructor cost, no consumer benchmark, no workstation run, no `src/` edits, and no edit to `frontier/atlas/catalog.json` (`permutation-atlas-valuation` owns catalogue import).
