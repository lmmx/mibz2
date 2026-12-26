# Mathematical & Algorithmic Basis of Separator-Parse Inverse BWT (SPI)

**Verdict: independent refutation + formal foundation (STOP on all SPI constructor families against the frozen 9.80 ms x1 net bar).**

This investigation establishes the Lean 4 reference semantics, checked equivalence laws, adversarial counterexamples, real Open-block structural census, and E1 Cachegrind lower-bound pricing for separator-parse inverse BWT (SPI), independently of the live Claude campaign (`origin/claude/focused-mayer-sr9l03`, checkpoints `b95d013c`, `43970de3`, and read-only W2 interim `af460534`). We do **not** duplicate W2's sorted/bucket-grouped (`spi-cell-kernel`) or sequential run-graph (`spi-forest-kernel`) constructors; instead we formalize the mathematics, test two previously unmeasured reductions (**two-sided `WordIET` run elimination `elimToSet X_c`** and **compact `both1`-chain collapse with 12-lane chase**), and price the complete constructor + consumer against the frozen 9.80 ms x1 net bar.

No native prototype is warranted because even the zero-mispredict theoretical floor of our best new reduction (`69.68 ms x1` constructor, **`-10.81 ms x1`** net at 1.3x checked bookkeeping) fails the frozen bar, and the measured E1 `merge_compact` + `collect_chain_heads` + `chase_chains_12` subtotal alone (`139.70 ms x1`, before any core elimination splits or dictionary byte emission) is **2.60x** the checked constructor budget (`53.83 ms x1`).

---

## 1. Anchor Numbers & Scope (read-only from UC campaign)

From `origin/claude/focused-mayer-sr9l03` (`model/MODEL.md`, `waves/W1/interval-maps.md`, `waves/W2/spi-consumer.md`, `waves/W2/spi--check.md`):

- **W1 consumer ceiling (unchecked):** `+61.4 ms x1` free-constructor ceiling (consumer `31.50`, removed `127.12`).
- **W2 checked consumer (`spi-consumer.md`, `c = ','`):** **`23.57 ms x1 [18.29, 35.55]`**, removed **`110.42 ms x1 [106.22, 131.32]`**, free-constructor ceiling **`+52.62 ms x1 [+41.10, +74.14]`** (40–48% of the 108.8–130.1 destination gap).
- **Constructor budgets to clear the frozen `9.80 ms x1` net bar:**
  - At `1.0x`: `110.42 - 23.57 - 9.80` = **`77.05 ms x1`** (`4.96 ns/run` at `r_x1 = 15.5487 M`).
  - At `1.3x` checked bookkeeping (`MODEL.md` s3.2): `(110.42 - 9.80) / 1.3 - 23.57` = **`53.83 ms x1`** (`3.46 ns/run`).
- **W2 `spi--check.md` measured constructor (not duplicated here):** `merge3` `63.80 ms x1` + `dfs2` `316.39 ms x1` + fixed `6.35 ms x1` = **`386.54 ms x1`** (`393.16 ms` malformed-safe with `+6.62` arena guard); checked net **`-422.72 ms x1`** (`-431.33` guarded).
- **Split discipline:** All new scripts and E1 runs read **TRAIN only** (`ord < 117` of `x1`, captured locally from `origin/bench-data` `windows/wikidata-20261019`, SHA-256 verified). No HELD block (`ord >= 117`) was read by our scripts. No modification was made to `claude/focused-mayer-sr9l03`.

---

## 2. Lean 4 Formalization & Checked Equivalence Laws

Module: [`research/spi-foundations/lean/SpiSpec.lean`](lean/SpiSpec.lean) (pinned toolchain `leanprover/lean4:v4.37.1`, matching `research/lean-bwt/lean-toolchain`).
Pure Lean 4 with zero Mathlib dependency (matching the repo's `WordIETMirror.lean` cross-toolchain seam idiom), verified with `lean research/spi-foundations/lean/SpiSpec.lean` (**exit 0, zero errors, zero warnings, zero `sorry`, zero custom axioms**). Axiom audit via `#print axioms` confirms every theorem depends solely on standard `[propext, Classical.choice, Quot.sound]`.

### Key theorems proved

| Theorem | Formal Statement & Meaning |
|---|---|
| `lf_injective`, `lf_psi`, `psi_lf`, `psi_strict_mono_same_F` | Exact `lf`/`psi` mutual inverse bijection on `[0, n)` for arbitrary `L : List UInt8`, with strict monotonicity on equal-`F` buckets. |
| `firstReturn_exists`, `firstReturn_spec` | For any `p : Nat`, any separator predicate `isSep : UInt8 -> Bool`, and any `x ∈ X = {x < n \| x = p ∨ isSep L[x]}`, `psi` returns to `X` in `1 ≤ k ≤ n` steps (proved via finite pigeonhole `exists_dup_lt`) with minimal `k` and exact byte word `w`. |
| `lfX_psiX`, `psiX_injective` | The backward first-return map `lfX` is the exact left inverse of `psiX` on `X`, so `psiX` is injective (hence a bijection on finite `X`). |
| `spellPsiX_eq_spellPsi` | **Exact inversion equivalence:** spelling `visits` steps along `psiX` and concatenating `returnWord`s produces the exact same byte sequence as spelling raw `psi` for the summed return times. |
| `returnWord_single_byte_last` | For single-byte `sepByte c`, any `p`-avoiding excursion ends with `c` and contains no earlier `c`. |
| `single_byte_prefix_free` | Distinct `p`-avoiding return words of a single-byte separator parse are **prefix-free** (explaining why `X_c`-rank order agrees with word-stream suffix order). |
| `Q_prime_constant_except_p` | On `X_c`, `L` equals `c` at every row except possibly the single index `p`, so `Q'` has **at most 3 pieces** (`1` when `L[p] = c` or `p` is at an endpoint and equal, `2` at an endpoint with `L[p] ≠ c`, `3` when strictly interior with `L[p] ≠ c`). |
| `psiX_same_word_mono` | If `x₁ < x₂` in `X_c` share return word `u` and avoid `p`, then every `z ∈ X_c ∩ (x₁, x₂)` has the exact same return time and word `u` and satisfies `psiX x₁ < psiX z < psiX x₂`. |
| `unrle1Aux_acc`, `unrle1_word_boundary_reset` | Exact bzip2 RLE1 state-machine (`unrle1`) boundary reset theorem: any non-separator quartet finishes inside its word and resets state; only separator runs of length ≥ 4 can cross word boundaries. |
| `refineCount_le_sum_sub_one`, `refineCount_ge_left` | For positive-width interval partitions `P, Q` of `[0, n)`, their common refinement satisfies `max(|P|, |Q|) ≤ |P ∨ Q| ≤ |P| + |Q| - 1`. |
| `elim_unary_no_growth` | Eliminating a `WordIET` run with `d_in` incoming and `d_out` outgoing intervals creates at most `d_in + d_out - 1` refined intervals, so whenever `min(d_in, d_out) = 1`, net piece growth is `≤ 0`. |

### Mathematical correction to W1 I1 & checked `#guard` counterexamples

All 11 executable `#guard` assertions in `SpiSpec.lean` pass in the Lean 4 kernel:

1. **Correction to W1 I1 (`Q' ≤ 3` does NOT imply `psiX` is image-contiguous on `SA(u) ∩ X_c`).**
   Lean caught an overstrong hypothesis when proving the interval-exchange lemma: `Q'` being constant (`c`) guarantees `LF(X_c \ {p}) ⊆ B_c` monotonicity and prefix-free words, **not** that `psiX` maps `SA(u) ∩ X_c` to a contiguous image interval! Because `L` bytes *two* steps before `y ∈ X_c` are unconstrained by `y₁ < y < y₂`, a row `y'` with a *different* preceding word can sit between `psiX(x₁)` and `psiX(x₂)`. Consequently, `psiX` is an interval exchange whose pieces are the **`p_self = r_word` maximal runs of the word-level BWT column `L_word`** (empirically `1.800 * D` on Wikidata `,`), **not** the `D` word buckets or `Q'` pieces.
   - **Checked counterexample (`#guard #8`):** `T = "ab,a,ab,b,ab,c,"` (`n = 15`), `L = "bcabbb,,,,a,aa,"`, `p = 7` (`L[p] = ','`, so **`Q'` is literally 1 piece**). Rows `7` and `8` both emit `"ab,"` and map to rows `6` and `11`, yet row `7 ∈ X_c` sits strictly between `6` and `11` with `returnWord (lfX 7) = "c," ≠ "ab,"`.
2. **Exact RLE1 cross-word-boundary counterexample (`#guard #9`, why `G1*` is mandatory):**
   `"a,,,,\x02b"` parses at the first comma into `["a,", ",", ",", ",", "\x02b"]`. Whole-block `unrle1` produces 6 commas + `'b'`; word-local `unrle1` leaves 4 commas + `'\x02'` + `'b'`. No individual word contains `,,`, so per-word scanning alone cannot detect this; a stream/piece guard (`G1*`, checking for 3 consecutive 1-byte separator words) is strictly necessary.
   Conversely, `#guard #10` verifies that a count byte equal to the separator (`"aaaa,b"`, count `44 = ','`) stays strictly inside `"aaaa,"` and matches whole-block `unrle1` (`48 + 2 = 50` bytes).
3. **Generic / non-JSON / adversarial edge cases (`#guard #1`–`#7`, `#11`):**
   - Non-JSON text `"banana$"` with separator `'a'`: exact round-trip.
   - Absent separator (`"hello world!"` with `','`): `X = {p}`, `V = 1`, `psiX p = p`, single word = entire block; safe fallback condition (`V < 256` in consumer).
   - All-separator block (`",,,,")`: `X = [0, n)`, every word length 1, caught as multi-cycle by `!psiCoverOk`.
   - Single-byte block (`n = 1`, `[0xFF]`, `p = 0`): exact.
   - Arbitrary binary bytes (`[0xFF, 0x00, 0x80, 0x01, 0x00, 0xFE, 0xFF, 0x00]`, sep `0x00`): exact.
   - **Both multi-cycle failure modes of `psiCoverOk` (`taken == V ∧ rawSum == n`):**
     - `#guard #6`: `L = [1, 0, 2]`, `p = 0`, `sep = 1` → `taken == V = 1`, caught by `rawSum = 2 < 3 = n`.
     - `#guard #7`: `L = [1, 0, 2]`, `p = 0`, `sep = 2` → `rawSum == n = 3`, caught by `taken = 1 < 2 = V`.
   - **Adversary lower-bound witness (`#guard #11`):** `"ax,by,"` vs `"az,by,"` — two valid single-cycle BWTs differing only in a non-separator byte produce distinct `psiX` return words, proving no exact constructor can skip inspecting arbitrary non-separator runs (`Ω(r)` input-reading lower bound).

### Generic semantics & safe-fallback contract

For any candidate `(n, p, L)` and arbitrary separator predicate `isSep` (no JSON or corpus-specific assumptions in dispatch):
1. Reject immediately if `n == 0` or `p >= n` (route to Open's refusal/fallback).
2. `psiX` is exact for any `isSep`, including absent separators (`V = 1`) and arbitrary binary bytes.
3. Enforce `G1*` (reject if 3 consecutive 1-byte `c` words exist in `psiX`, plus `V < 256` or dictionary/depth/arena cap guards) and `psi-cover` (`taken == V ∧ ∑ w * rawlen == n`).
4. Any refusal falls back cleanly to Open's shipped route with block CRC unchanged.

---

## 3. Real Open-Block Structural Census (TRAIN Only)

Scripts: [`scripts/spi_structural_census.py`](scripts/spi_structural_census.py).
Outputs: [`out/census_comma_train117.json`](out/census_comma_train117.json), [`out/census_comma_probe5.json`](out/census_comma_probe5.json), [`out/multisep_train10.json`](out/multisep_train10.json).

### 3.1 Full 117-block TRAIN census for `c = ','` (`r = 7,632,909`, `n = 105,298,817`)

| Invariant | Exact TRAIN117 value | Note |
|---|---:|---|
| `n_ref / r` (`\|F-runs ∨ L-runs\| / r`) | **`1.2188`** | Common refinement barely exceeds `1.0 r` (tight vs `2r - 1` upper bound). |
| `r_c / r` (number of `,` L-runs / `r`) | **`0.005395`** | Only **~352 `,`-runs/block** (e.g., block 0: 31,117 `,`-rows cluster into just **267 `,`-runs**, max run length 6,485). |
| `in_deg = 1` / `r` | `0.9296` | Matches W1 I4 (`0.9296`). |
| `out_deg = 1` / `r` | `0.9075` | Matches W1 I4 (`0.9075`). |
| `both1` (`in=1 ∧ out=1`) / `r` | **`0.8896`** | `6,790,111 / 7,632,909` runs. |
| `both1_nonsep` / `r` | **`0.8847`** | **88.5% of all `L`-runs** are pure degree-(1,1) non-separator relays. |
| `core_nonsep` (`r - both1_nonsep`) / `r` | **`0.1153`** | Remaining graph after collapsing all `(1,1)` non-separator chains. |
| `V / r` | `0.4653` | `30,352` rows/block mean. |
| `p_self / r` (`L_word` runs / `r`) | **`0.0999`** | Matches W1 I1 (`~6,516`/block). |
| `D / r` (distinct words / `r`) | **`0.0555`** | `p_word_only / r == D / r` exactly (`1.800 = p_self / D`). |
| `n_patricia / r` (compact prefix trie) | **`0.0811`** | **15.2x smaller** than uncompacted `n_trie / r = 1.2354`. |
| `lambda / r` (dict bytes / `r`) | `2.4023` | `~157 KiB`/block. |
| `Q'` pieces distribution | `{3: 107, 2: 6, 1: 4}` | **117/117** in `{1, 2, 3}`, confirming `Q_prime_constant_except_p`. |
| `all_single_cycle` / `g1_star_refusals` | `true` / `0` | 117/117 exact, 0 refusals for `','`. |

### 3.2 Reduction A: Two-sided `WordIET` run elimination (`elimToSet X_c`, 5 TRAIN blocks: `0, 5, 10, 37, 90`, `r = 354,485`)

Neither W1 nor W2 measured arbitrary-order two-sided `WordIET` elimination (Open's own mechanism, applied to `X_c` instead of `R`). Every non-`X_c` run `j` is eliminated by replacing its `d_in` incoming and `d_out` outgoing intervals with their common refinement (`≤ d_in + d_out - 1` pieces).

| Order | `total_refined / r` | `elim_steps / r` | `unary_steps / r` | `branch_steps / r` | `max_live_edges / r` | `max_degree_seen` | `final_edges / r` | `self_loop_nodes` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`max_width`** (Open-style) | **`1.5476`** | 0.9931 | 0.9028 | 0.0904 | **1.2266** | **1,949** | **0.1024** | **0** |
| `min_exp` (`d_in + d_out - 2`) | `1.5476` | 0.9928 | 0.9339 | 0.0590 | 1.2266 | 10,155 | 0.1251 | 101 |
| `unary_min_exp` | `1.5536` | 0.9929 | 0.9342 | 0.0587 | 1.2266 | 10,164 | 0.1249 | 95 |
| `min_width` | `1.7356` | 0.9928 | 0.9342 | 0.0587 | 1.2266 | 10,169 | 0.1249 | 96 |
| `row_order` | `1.7792` | 0.9930 | 0.9265 | 0.0665 | 1.2266 | 4,097 | 0.1181 | 43 |

- **Compare against W1/W2:** `max_width` `elimToSet X_c` achieves **`1.548 r`** (block 0: `1.508 r`), **15.8% below** W2 forward `dfs2` (`1.838 r`) and **55.8% below** backward suffix-trie (`3.500 r`), with **monotonically non-increasing live edges (`≤ n_ref = 1.227 r`)** and **0 self-loops** (vs 95–101 for degree-first orders).
- **Why it still cannot clear the bar:** `elimToSet X_c` still eliminates **`0.993 r`** runs (including all `0.881 r` thin degree-(1,1) runs, whereas Open only eliminates `0.17 r` wide runs!) and emits **`1.548 r = 24.06 M x1`** refined compositions, plus `merge` and dictionary bytes.

### 3.3 Why `both1_nonsep` chains resist cheap collapse (locality & length anatomy)

On TRAIN blocks `0, 5, 10, 37, 90`:
- `chains ≈ 0.266 r` (24-block sample: `424,730 / 1,596,718`), **`mean_len = 3.19–3.33`** (`p50 = 1–2`, `p90 = 8`, `max = 40–42`).
- **Spatial locality of hops (`|target_run - k|`):** **`99.6%–99.9%` jump `> 64` runs away** (77%–91% jump `> 4,096` runs; median jump `≈ r / 4.5`) — completely global across the `r`-entry table.
- **Run widths of `both1`:** **`94.7%–98.9%` have `width ≤ 16`** — confirming why Open retains them in `R` rather than paying a constructor step to eliminate them.

### 3.4 Multi-separator invariance law (10 TRAIN blocks: `0, 10, ..., 90`)

| sep | `V/r` | `r_c/r` | `both1ns/r` | `core/r` | `p_self/r` | `D/r` | `p_self/D` | `pat/r` | `trie/r` | `lam/r` | `g1*` | `Q'` dist |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `,` | 0.4402 | 0.0059 | **0.8809** | 0.1191 | 0.0997 | 0.0571 | 1.747 | 0.0833 | 1.2664 | 2.365 | 0 | `{3:8, 1:2}` |
| `:` | 0.6268 | 0.0117 | **0.8759** | 0.1241 | 0.1074 | 0.0598 | 1.795 | 0.0880 | 1.5487 | 2.279 | 0 | `{3:10}` |
| `"` | 1.9516 | 0.0133 | **0.8769** | 0.1231 | 0.1226 | 0.0527 | 2.329 | 0.0761 | 1.0891 | 1.587 | 0 | `{1:3, 3:7}` |
| `}` | 0.1811 | 0.0006 | **0.8861** | 0.1139 | 0.0614 | 0.0394 | 1.557 | 0.0575 | 4.1203 | 6.368 | 0 | `{3:10}` |
| `{` | 0.1811 | 0.0022 | **0.8842** | 0.1158 | 0.0483 | 0.0349 | 1.382 | 0.0529 | 3.3257 | 5.198 | 0 | `{3:10}` |
| `a` | 0.7157 | 0.0172 | **0.8713** | 0.1287 | 0.1030 | 0.0633 | 1.628 | 0.0910 | 1.6462 | 2.747 | **1** | `{3:9, 2:1}` |
| `e` | 0.8551 | 0.0214 | **0.8677** | 0.1323 | 0.1082 | 0.0684 | 1.582 | 0.0979 | 1.8712 | 2.690 | 0 | `{3:7, 1:2, 2:1}` |
| `0` | 0.3270 | 0.0587 | **0.8346** | 0.1654 | 0.1111 | 0.0761 | 1.459 | 0.1074 | 4.2684 | 6.289 | **9** | `{3:9, 2:1}` |
| `\n` | 0.0011 | 0.0000 | **0.8863** | 0.1137 | 0.0011 | 0.0011 | 1.000 | 0.0015 | 12.7989 | 12.832 | 0 | `{2:8, 3:2}` |
| `0x00` | 0.0005 | 0.0003 | **0.8860** | 0.1140 | 0.0005 | 0.0005 | 1.000 | 0.0007 | 12.7327 | 12.829 | 0 | `{3:5, 2:5}` |

Three structural laws hold universally across all 10 separators:
1. **`Q' ∈ {1, 2, 3}` on 100/100 block-separator pairs.**
2. **`both1_nonsep / r` is pinned at `0.835–0.886` regardless of separator** (it is an invariant of the underlying `F`-run ↔ `L`-run graph, not the separator).
3. **`G1*` is non-vacuous** (refusing `1/10` blocks on `'a'` and `9/10` on `'0'`), and **no single-byte separator escapes the `V/r` vs `lambda/r` trade-off** (rare bytes collapse `V` and `p_self`, but blow up `lambda/r` to `12.83`, making the dictionary the entire text).

---

## 4. E1 Cachegrind Floor Benchmark & Complete Ranking

Standalone safe Rust crate: [`research/spi-foundations/bench/src/main.rs`](bench/src/main.rs) (built in `/tmp/uc-work/bench-target`, zero target dirs in repo).
Measured with Valgrind Cachegrind at **i9 geometry** (`I1=32K/8`, `D1=32K/8`, `L2=256K/4`, `L3=2M/16`, `--branch-sim=yes`) on the exact same 24-block TRAIN sample (`0, 5, ..., 115`; `r = 1,596,718`, `n_ref = 1,943,104`, `both1 = 1,412,488`, `heads = 424,730`, `mean_chain_len = 3.326`) as W2 `spi--check.md`. Priced deterministically by [`scripts/price_core_floor.py`](scripts/price_core_floor.py) → [`out/core_floor_price.json`](out/core_floor_price.json).

### 4.1 Per-primitive E1 measurements (`r_x1 = 15.5487 M`)

| Kernel | `Ir/run` | `Bcm/run` | `D1mr/run` | `L2mr/run` | `L3mr/run` | Issue (ms x1) | Mispred (ms x1) | Total priced (ms x1) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `merge_deg_only` (intersection only, 0 writes) | 28.519 | 0.2471 | 0.1874 | 0.1809 | 0.0000 | 22.70 | 14.02 | **36.73** (43.57 w/ stream L2) |
| `merge_compact` (4 B/run `nxt[k]`, no `ehi`/`erec`) | 45.554 | 0.2573 | 0.2992 | 0.2603 | 0.0096 | 36.27 | 14.60 | **60.71** (stream L2) |
| `collect_chain_heads` (find `0.266 r` heads) | 19.424 | 0.3613 | 0.5755 | 0.1287 | 0.0001 | 15.46 | 20.50 | **35.97** (issue + bcm only) |
| `chase_chains_12` (12-lane over `0.885 r`, 22.49 Ir/hop, **0.3575 Bcm/hop**) | 19.896 | 0.3162 | 0.6444 | 0.0992 | 0.0000 | 15.84 | 17.95 | **35.84** (w/ rand L2 MLP) |

**Key physical finding:** 12-lane interleaving *does* hide memory latency (`L3mr = 0.000`, `L2mr = 0.112/hop`, 3.5x lower than W2 `dfs2`'s `0.393 L2mr/event`), **but cannot escape the short-chain exit misprediction wall:** `mean_chain_len = 3.326` means 1 in 3 hops exits its chain (`0.3575 Bcm/hop`), costing **`17.95 ms x1`** in branch mispredicts alone (plus `15.84 ms` issue and `35.97 ms` head collection). Meanwhile, even `merge_compact` alone (`60.71 ms x1`) exceeds the entire `53.83 ms x1` checked budget!

### 4.2 Final Ranking of All SPI Constructor Factorizations (`c = ','`, x1 ms, vs frozen `9.80 ms x1` net bar)

| Rank | Constructor factorization | Source | Constructor (ms x1) | Consumer (ms x1) | Net 1.0x | Net 1.3x checked | Verdict |
|---:|---|---|---:|---:|---:|---:|---|
| — | *Zero-mispredict theoretical floor* (`22-Ir` merge + 12-lane issue only + optimistic core `0.625 r @ 3 ns` + fixed `7.18`, **free dict & head-collect**) | this work | `69.68` | 23.57 | +17.17 | **-10.81** | **Fails 9.80 checked even in zero-mispredict fantasy** |
| 1 | **Compact `both1`-chain collapse + 12-lane chase + optimistic `core` (`max_width` `WordIET`)** | this work (E1) | **`168.85`** (139.70 w/o core) | 23.57 | -82.00 | **-139.73** | **STOP** (2.3x faster than W2 `dfs2`, still 3.1x over checked budget) |
| 2 | Run-forest DFS (`merge3` + `dfs2`, W2 `spi--check.md`) | W2 checked (E1) | `386.54` (393.16 guarded) | 23.57 | -299.69 | **-422.72** (-431.33 guarded) | **STOP** |
| 3 | Sorted/bucket-grouped cells (`K-iii` / `K-ii`, W2 `spi-cell-kernel`) | W2 (E1) | `615.8` / `777.3` | 31.50 (W1) | — | — | **STOP** (13.37–19.02 ns/cell) |
| 4 | Backward suffix-trie cell induction (`3.500 r` cells) | W1 I2 | dominated | — | — | — | **STOP** |
| 5 | Open-to-SPI composition (`psi_R -> psi_X`, `X ∩ R = 2.87%`) | W2 `spi-consumer` | `0.826 m` steps | 23.57 | -5.9 | — | **STOP** |

### 4.3 Tight Lower Bounds & Reopen Condition

Across every known exact constructor of `psi_{X_c}` from `(L, p)` (or from run records):
1. **Input-reading bound (adversary-proved, Lean `#guard #11`):** `Ω(r)` runs must be inspected (`15.55 M x1`).
2. **Interval alignment bound (E0 + E1):** Discovering `F`-to-`L` run adjacency requires computing `n_ref = 1.219 r` common-refinement intersections; even `merge_deg_only` (zero writes) costs **`28.52 Ir/run + 0.247 Bcm/run = 36.73 ms x1`**, and `merge_compact` costs **`60.71 ms x1`** (`> 53.83 ms x1` checked budget).
3. **Unary-relay bound (E0 + E1):** `0.885 r` (`13.76 M x1`) runs are degree-(1,1) non-separator relays with **99.6–99.9%** jump distance `> 64` runs and `mean_len = 3.26–3.33` (`0.3575 Bcm/hop` exit mispredicts).
4. **Refinement / elimination bound:** Even the best two-sided `WordIET` order (`max_width`) executes **`1.548 r` (`24.06 M x1`)** refined compositions (`0.885 r` unary + `0.66 r` core/branch), beating forward `dfs2` (`1.838 r`) by 15.8% and backward (`3.500 r`) by 55.8%, but nowhere near `0.13 r`.
5. **Reopen only if** a genuinely non-run-refinement representation delivers `psi_{X_c}` (or an equivalent `≤ 24 ms x1` consumer intermediate) in **`≤ 53.83 ms x1` checked** (`≤ 3.46 ns/run`, **all-in including `F`↔`L` alignment, dictionary, RLE1 `G1*`, `psi-cover` guard, and malformed-safe fallback**), and keeps worker working set + `0.88 MiB` output under the `2 MiB` L3 share.

---

## 5. Witness Commands

```sh
# 1. Lean 4.37.1 proof check (exit 0, 0 errors, 0 warnings, 0 sorry)
lean research/spi-foundations/lean/SpiSpec.lean

# 2. Full 117-block TRAIN census (requires UC_DATA=/tmp/uc-work/data from bench-data wikidata.bz2)
python3 research/spi-foundations/scripts/spi_structural_census.py \
  --data /tmp/uc-work/data --elim-ids 0 \
  --out research/spi-foundations/out/census_comma_train117.json

# 3. 5-block WordIET elimination order comparison
python3 research/spi-foundations/scripts/spi_structural_census.py \
  --data /tmp/uc-work/data --ids 0 5 10 37 90 --elim-ids 0 5 10 37 90 \
  --out research/spi-foundations/out/census_comma_probe5.json

# 4. E1 Cachegrind floor benchmark (i9 geometry, 24 TRAIN blocks)
CARGO_TARGET_DIR=/tmp/uc-work/bench-target cargo build --release \
  --manifest-path research/spi-foundations/bench/Cargo.toml
valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes \
  --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
  --cachegrind-out-file=/tmp/uc-work/cg_core_l2.out \
  /tmp/uc-work/bench-target/release/spi-core-floor all $(seq 0 5 115)
valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes \
  --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64 \
  --cachegrind-out-file=/tmp/uc-work/cg_core_l3.out \
  /tmp/uc-work/bench-target/release/spi-core-floor all $(seq 0 5 115)
python3 research/spi-foundations/scripts/price_core_floor.py
```
