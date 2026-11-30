# Registration: exact BWT band decomposition and anchor-alignment census

Frozen on 30 November 2026, before any enumeration or block was read. Claim `permutation-product-discovery`. It follows the [return-band census receipt](../../../frontier/atlas/products/2026-11-30-return-band-census.md), whose smallest distinct next question this tests:

> Can an anchor set be chosen so that `a + e` is small and adjacent anchors' walks re-anchor together? For example, anchors placed so that every run boundary falls at a band boundary already paid for. The aim is `B << r` at a sparse `m`. If not, the band product belongs to the dense-anchor regime (a move-structure FL for the whole block, `B ≈ r`, `16 B·r ≈ 1.15 B` per row against the T-vector's `4 B` per row).

## Mathematical claims (Part A, frozen before finite check)

Let `p = FL` be the forward BWT permutation on `[0, n)` with source label `F[x] = L[FL[x]]` (`r` maximal runs of `L`, hence `d = r - 1` FL-run boundaries), and let `A ⊆ [0, n)` be any nonempty anchor set of size `m = |A|`.

1. **Monotonicity / non-reconvergence.** If two rows `x1 < x2` emit the same `k`-byte word under `FL`, then `FL^(t+1)(x2) - FL^(t+1)(x1) >= FL^t(x2) - FL^t(x1)` for all `0 <= t < k`, with equality if and only if `[FL^t(x1), FL^t(x2)]` lies in a single FL-run.
2. **Exact BWT band identity.** An adjacent anchor pair `(x-1, x) ⊆ A` is a band break if and only if its forward walk hits a `d`-break (FL-run boundary) or an `e`-break (mixed anchor boundary) before returning to `A`. Therefore
   `B(A) = a(A) + d_reach(A) + e_reach(A)`
   holds with exact equality on every BWT, where:
   - `a(A)` counts contiguous intervals of `A`;
   - `d_reach(A)` counts FL-run boundaries `(z-1, z)` (with `|{z-1, z} ∩ A| != 1`) whose backward `LF`-orbit — stepping only while staying inside one `L`-run (`L[u-1] == L[u]`) and outside `A` — reaches an adjacent anchor pair `(x-1, x) ⊆ A` (at `t = 0` if `z-1, z ∈ A`, else `t >= 1`);
   - `e_reach(A)` counts anchor-membership boundaries `(z-1, z)` (`|{z-1, z} ∩ A| == 1`) whose backward `LF`-orbit from `t >= 1` (requiring `L[z-1] == L[z]` first) reaches `(x-1, x) ⊆ A`.
3. **Step-0 lower bound.** Every band lies inside one FL-run, so `B(A) >= a_F(A) >= r_hit(A)`, where `r_hit(A)` is the number of FL-runs intersecting `A` and `a_F(A)` is the number of anchor intervals after splitting at FL-run boundaries. Achieving `B <= m/4` therefore requires `m / r_hit(A) >= 4` at step 0 alone.
4. **L-run union corollary.** If `A` is a union of maximal `L`-runs plus `orig_ptr`, every `e`-break except at most 2 around `orig_ptr` has `L[z-1] != L[z]`, so `e_reach(A) <= 2`.
5. **Non-BWT separation.** On arbitrary permutations, strict inequality `B(A) < a + d_reach + e_reach` occurs because adjacent walks can separate at a `d`-break and re-converge with equal word and displacement.

**Finite falsifier (Part A):** Exhaustively test claims 1–3 and exact orbit reconstruction on every binary string of length `n = 1..=8` (`87,210` `(BWT, A)` cases) and every ternary string of length `n = 1..=6` (`53,907` `(BWT, A)` cases; `141,117` BWT cases in all), plus a search over general permutations of `n = 1..=5` to exhibit a minimal non-BWT counterexample to equality. A single BWT failure falsifies claim 2.

## Real-block anchor-alignment census (Part B)

**Corpus and population:** `corpora/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`bench/wikidata.json`), all 431 blocks. Primary population: the 233 blocks with `1/64 <= r/n < 0.21` (matching `return-band-census`). Every anchor rule is fixed before reading any block; no parameter is fitted to the data, so there is no train/held-out split.

**Anchor families (every family includes `orig_ptr`):**
- **Control (`l_le_16`):** union of maximal `L`-runs of length `<= 16` (reproduces `A16` of `return-band-census`).
- **Sparse candidates (9 families, decision-bearing):**
  1. `fl_le_16`: union of maximal FL-runs of length `<= 16` (F-space dual of `l_le_16`, aligned with FL-runs, same `m`).
  2. `fl_ge_64`: union of maximal FL-runs of length `>= 64` (`r_hit << r`, `m / r_hit >= 64`).
  3. `fl_ge_256`: union of maximal FL-runs of length `>= 256` (`m / r_hit >= 256`).
  4. `fl_ge_1024`: union of maximal FL-runs of length `>= 1024` (`m / r_hit >= 1024`).
  5. `l_ge_64`: union of maximal `L`-runs of length `>= 64` (`e_reach <= 2`, small `a`).
  6. `l_ge_256`: union of maximal `L`-runs of length `>= 256` (`e_reach <= 2`, small `a`).
  7. `l_ge_1024`: union of maximal `L`-runs of length `>= 1024` (`e_reach <= 2`, small `a`).
  8. `fbucket_top1`: entire F-bucket of the block's single most frequent byte (`a <= 2, e <= 4`, pure `d_reach`).
  9. `prefix_12pct`: single contiguous interval `[0, floor(n/8))` (`m/n = 0.125`, matching `l_le_16`, with `a <= 2, e <= 3`).
- **Dense move-structure endpoint (reported separately, not judged as a contraction):**
  10. `all_rows`: `A = [0, n)`, `m = n`, exact `B = r`, zero dictionary. Reports `16B` vs `4n` T-vector bytes, `ff_steps/visit` and `ff_max`.

## Charges and anti-transcript accounting

Same byte model as `return-band-census`:
- Edge table: `4m` bytes.
- Band table: `12B` bytes without navigation, `16B` bytes with 4 B destination-band index.
- Dictionary: `dict_bytes` = sum of lengths of distinct emitted words of length `>= 2` (same set for both edge and band tables). Also report `distinct_words` and `one_use_dict_bytes` (distinct words of length `>= 2` visited only once on the block's orbit) to audit transcript inflation.
- Totals: `edge_total = 4m + dict_bytes`, `band16_total = 16B + dict_bytes`, `band12_total = 12B + dict_bytes`.
- Navigation diagnostic: `visits`, `ff_steps/visit`, `ff_max`.

## Exactness and invariant gates (VOID if any fails)

On every one of the 431 blocks × all 11 families (4,741 cells):
- Band walk from `orig_ptr` reproduces `mibz2::bwt::walk` byte for byte;
- Every anchor is covered by exactly one band (`sum(width) == m`);
- `B == a + d_reach + e_reach` holds exactly;
- `B >= a_F >= r_hit` holds;
- `e_reach <= 2` holds on `l_le_16`, `l_ge_64`, `l_ge_256`, `l_ge_1024`;
- `B == r` holds on `all_rows`;
- `l_le_16` primary totals reproduce `return-band-census` (`m = 26,567,581`, `B = 14,438,638`).

## Decision rule (primary population of 233 blocks, summed over blocks)

- **PASS (sparse band contraction witness):** at least one of the 9 sparse candidate families satisfies all three:
  1. `16·B <= 4·m` (i.e., `B <= m/4`: band table with navigation beats its own edge table);
  2. `16·B + dict_bytes <= 4·m(l_le_16) + dict_bytes(l_le_16)` (total bytes including dictionary do not exceed Open's `A16` edge+dict control);
  3. `visits <= 0.50·n` (genuine sparse contraction).
- **OBSTRUCTION (scoped to the 9 tested sparse families):** no tested sparse candidate satisfies all three criteria. Report which criteria each family passes or fails, its exact `a / d_reach / e_reach` breakdown, `B/r`, `one_use_dict_bytes`, and whether any achieves `12·B <= 4·m` without navigation.
- **`all_rows` (dense move structure):** reported separately as a dense endpoint diagnostic, never judged as a contraction.

## Out of scope

No timings, no constructor cost, no consumer benchmark, no workstation run, no changes to `src/`, and no edit to `frontier/atlas/catalog.json` (`permutation-atlas-valuation` owns catalogue import).
