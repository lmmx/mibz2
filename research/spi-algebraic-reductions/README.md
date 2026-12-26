# Mathematical and Algorithmic Foundations of Separator-Parse Inverse BWT (SPI)

Independent research contribution on branch `research/spi-algebraic-reductions`, cut from
`origin/master` `d870a2a50`. Strictly read-only with respect to the live UC intermediate campaign
(`claude/focused-mayer-sr9l03`, W0 `b95d013c`, W1 close `43970de3`, W2 interim `af460534`).
Does **not** duplicate W2's `spi-cell-kernel` (`K-ii`/`K-iii`) or `spi-forest-kernel`
(`merge3 + dfs2`). No production merges, no CI dispatch, no i9 runs.

**Split discipline:** On `x1` (Wikidata Open blocks, 233 blocks, SHA-256 verified: 933 files,
0 bad), **only TRAIN blocks (`ord < 117`) were read.** No HELD block (`ord >= 117`) was read.
Non-JSON controls (`records`, `random`, `text-x8`) come from the repository's existing corpora.

---

## 0. Executive Verdict

**STOP for native admission of every known SPI constructor — including the new Byte-Class Schur
Complement (BCSC) factorization — with exact formal proofs, tight lower bounds, a genuinely new
structural discovery, and an exact end-to-end proof-and-price table.**

The checked SPI consumer (`W2/spi-consumer.md`) is real and destination-scale
(`23.57 ms x1 [18.29, 35.55]`, free-constructor ceiling `+52.62 ms x1 [+41.10, +74.14]`).
Clearing the frozen `9.80 ms x1` net bar leaves a total **constructor budget** of:

- **`77.05 ms x1 [65.53, 98.57]`** all-in (1.0× unmargined; `89.09` on the s1 cost-map basis)
- **`53.83 ms x1`** checked (W2 `spi--check.md` §8.1)

Every exact constructor family — both W2's and our two new independent reductions — misses this
budget:

| Constructor family | Source / Evidence | Events / work per run `r` | Constructor ms x1, central [lo, hi] | Net vs 9.80 bar (`110.42 − 23.57 − ctor` ≈ `86.85 − ctor`) | Verdict |
|---|---|---:|---:|---:|---|
| W2 `K-ii` (256-bucket queues) | W2 `spi-cell-kernel.md` (E1) | 1.838 r cells @ 19.02 ns | 777.3 [424.8, 1010.5] | -681.7 [-943.3, -320.0] | STOP (W2) |
| W2 `K-iii` (sorted-node DFS) | W2 `spi--check.md` (E1, repro) | 1.838 r cells @ 12.66 ns | 552.8 [285.2, 871.1] | -638.8 [-1072.5, -172.2] (chk) | STOP (W2) |
| W2 `merge3 + dfs2` (run graph + trie DFS) | W2 `spi--check.md` (E1, repro) | 1.00 r merge + 1.838 r dfs2 | 383.7 [217.6, 540.5] | -296.9 [-453.7, -130.8] | STOP (W2) |
| W2 `K-floor` (idealized lean K-iii) | W2 `spi-cell-kernel.md` (bound) | 1.838 r cells @ 3.85 ns | 181.7 [127.7, 326.9] | -86.1 [-259.7, -22.9] | STOP (W2) |
| W2 `dfs2` zero-misp floor | W2 `spi-forest-kernel.md` (bound) | 22 Ir merge + 25 Ir/event dfs2 | 85.7 (entire budget) | -8.7 vs 77.05 | STOP (W2) |
| **Two-level nested SPI (`punct → ,`)** | **This work (E0, 12 TRAIN blk)** | **≥ 5.034 r** (`E_fwd(S₁)+V₁`) | ≥ 400+ (dominated) | strictly dominated by 1-level | **STOP** |
| **BCSC-v1 (`live[pid]` + quicksort)** | **This work (E1, 4 TRAIN blk)** | **1.509 r** out, 1,273 Ir/r | **1,784.1 [1466.9, 2757.4]** (`1,430` no-flat) | **-1,697.3** | **STOP** |
| **BCSC-v2 (zero-indirection + radix sort)** | **This work (E1, 4 TRAIN blk)** | **1.509 r** out, 664.3 Ir/r | **905.5 [660.8, 1767.7]** (`893.9` no-rope) | **-818.7** | **STOP** |
| **BCSC-floor (0-miss, 0-misp, 20 Ir/out)** | **This work (analytical bound)** | 1.0 r init + 1.113 r sort + 1.509 r merge + flat | **82.2–91.2** (ws > 2 MiB) | **-5.2 to -14.2** vs 77.05 (**-28.4 to -37.4** vs 53.83 chk) | **STOP** |

*(Note: W2's consumer+removed ledger gives `110.42 − 23.57 = 86.85 ms x1`, so clearing `9.80` needs
constructor ≤ `77.05 ms x1` at 1.0× or ≤ `53.83 ms x1` checked. W1's unverified `+61.4` consumer
ceiling was already corrected downward to `+52.62` by W2 `spi-consumer.md`. All BCSC E1 numbers
use W2's exact Cachegrind geometry: `I1=D1=32 KiB 8-way 64 B`, `LL=256 KiB 4-way` (i9 L2) and
`LL=2 MiB 16-way` (10-worker L3 share), on `x1` TRAIN blocks `0, 37, 73, 90`, `r_sum = 306,914`,
`scale_x1 = 15.549 M / 306,914 = 50.66×`, MODEL s2 prices: `Ir/4 × 0.205 ns`, mispredict `3.65 ns`,
L2→L3 read `4.45 ns` central / `1.33 ns` lo, L3→DRAM read `15.0 ns` central / `87.8 ns` hi.)*

---

## 1. Independent Mathematical Results (Lean 4.37.1, Zero `sorry`, Zero Custom Axioms)

Self-contained executable reference semantics and formal proofs live in
[`lean/SPI.lean`](lean/SPI.lean) (zero external dependencies; aligned with
`research/lean-bwt/LeanBwt/{BWT,FirstReturn,IET}.lean` conventions). Verified with
`lean research/spi-algebraic-reductions/lean/SPI.lean` (exit 0, zero warnings, output in
[`out/lean-verify.txt`](out/lean-verify.txt)).

All 12 proved theorems depend **only** on standard Lean axioms (`propext`, `Classical.choice`,
`Quot.sound`; `absent_sep_singleton` depends only on `propext`):

1. **Exact LF bijection and piecewise run translation (`lf_lt_lf_iff`, `lf_injective`,
   `lf_step_const_L`, `lf_run_translate`):** proved on *arbitrary* columns `L : Fin n → Nat`
   (no valid-BWT hypothesis required).
2. **F-bucket coordinate isomorphism (`lf_mem_bucket`, `lf_mono_on_sep`,
   `lf_sub_bucketStart_eq_rank`):** for any single-byte separator `c`, `LF` maps
   `X_c \ {p}` bijectively and strictly monotonically onto `F_c \ {LF(p)}`, with
   `LF(i) − C(c) = #{j < i | L[j] = c}`. Thus X-rank and F-bucket offset coincide up to a shift
   of at most 1 at `p` — zero rank search needed.
3. **Word-level order preservation (`psi_mono_of_eq_F_spec`, `psi_iter_lt_of_same_prefix`):**
   for **any** column `L` (even multi-cycle, non-JSON, or arbitrary 256-byte alphabet), if
   `x < y` share the first `k` forward symbols `F[ψ^j(x)] = F[ψ^j(y)]` for `0 ≤ j < k`, then
   `ψ^k(x) < ψ^k(y)`.
4. **General Run-BWT reduction (`origPtr_retained`, `absent_sep_singleton`):**
   `p ∈ X` always guarantees `V ≥ 1`. When `isSep` matches no byte of `L`, `X = {p}`
   (`V = 1, P = 1, D = 1`), and `W(p)` is the full inverse BWT of `(L, p)`. **Consequence:**
   no exact SPI constructor can have worst-case complexity `O(D + P)` independent of `r`
   (closing W2 §8.3 reopen condition 2 in the worst case; even with frequent separators, embedding
   a separator-free high-`r` word `t₀` before dummy separators preserves the `Ω(r)` input bound).
5. **Schur-complement / IET elimination equivalence (`IsFirstReturn.unique`, `tower_one_step`,
   `tower_two_step`, `elimChain_isFirstReturn`, `rawWord_add`, `elimChainWord_eq_rawWord`):**
   given exact first-return `(succ_S, word_S)` on `S` with `X ⊆ S`, eliminating any subset
   `U ⊆ S \ X` through finite `ElimChain` compositions preserves exact first-return times,
   destinations, and concatenated forward return words.
6. **Single-cycle exact-period theorem (`singleCycle_exact_period`):**
   if `Ψ_X` completes a cycle of `m` steps returning to `p` with cumulative return times `T_sum`,
   no strictly earlier `0 < j < T_sum` visits `p` under `ψ`. Thus `raw_n == n ∧ trace_cycle == V`
   are **both necessary and sufficient** to reject every multi-cycle invalid column `L`.
7. **Exact common-refinement lower bound (`sortedUnion_add_sortedInter`,
   `common_refinement_bounds`):** for two interval partitions of `[0, n)` with `|A|, |B|`
   intervals sharing `s` interior boundaries,
   `|A ∨ B| = |A| + |B| − 1 − s ≥ max(|A|, |B|)`.
   Applies symmetrically to **both** backward cells (`P_frag ∨ P_L`) and forward cells
   (`P_pref ∨ P_Ψ`).

### Executable Generic & Adversarial Cases Verified in Lean (`#eval`)

| Case | Result | What it proves |
|---|---|---|
| `json` (`n=26`) | `V=4, P=4, D=4, spell_eq_T=true, schur_eq_ref=true` | exact SPI + Schur on JSON |
| `english` (`n=41`) | `V=2, P=2, D=2, spell_eq_T=true, schur_eq_ref=true` | exact non-JSON prose |
| `absent_sep` (`"banana"`) | `V=1, P=1, D=1, spell_eq_T=true, schur_eq_ref=true` | exact full-iBWT reduction |
| `all_sep_rle1` (`",,,,\x02"`) | `V=5, P=2, D=2, spell_eq_T=true, schur_eq_ref=true` | valid RLE1 all-separator |
| `all_a_rle1` (`"aaaa\x02"`) | `V=1, P=1, D=1, spell_eq_T=true, schur_eq_ref=true` | valid RLE1 all-equal non-sep |
| `all_sep_raw_periodic` / `all_a_raw_periodic` | `ref=false` (`multi_cycle_in_X` / `raw_n_mismatch`) | raw periodic strings aren't single-cycle BWTs |
| `one_nonsep` / `one_sep` (`n=1`) | `V=1, P=1, D=1, spell_eq_T=true, schur_eq_ref=true` | minimum valid block |
| `binary` (`0x00, 0xFF, 0x80, ...`) | `V=4, P=4, D=4, spell_eq_T=true, schur_eq_ref=true` | arbitrary 256-byte alphabet |
| `rle1_cross_sep` (`",,,,X,a"`) | `V=6, P=3, D=3, spell_eq_T=true, schur_eq_ref=true` | word-local RLE1 requires `G1*` guard |
| `wrap_prefix` (`"ab,a"`) | `words=[[97], [97,98,44]], ok=true` | wraparound word can be a **strict prefix** of another word |
| `multi_no_sep_stray` (`L=[1,0,2], p=2, sep=2`) | `ok=false, reason=raw_n_mismatch (V=1, rawSum=1)` | `raw_n == n` guard is **necessary** |
| `multi_with_sep_stray` (`L=[1,0,2], p=2, sep=0`) | `ok=false, reason=multi_cycle_in_X (V=2, rawSum=3)` | `trace_cycle == V` guard is **necessary** |
| `empty` / `oob` (`n=0` / `p>=n`) | `ok=false` (`empty` / `orig_ptr_oob`) | safe refusal |
| `f_bucket_iso` | `ok=true, count_comma=4, cStart=8` | exact F-bucket coordinate identity |

---

## 2. Real Open-Block Structural Census (117/117 `x1` TRAIN, `sep = ','`)

From [`scripts/nested_census.py`](scripts/nested_census.py) ->
[`out/train117-summary.json`](out/train117-summary.json) (`n = 105,298,817`, `r = 7,632,909`):

| Metric | Value (pooled 117 TRAIN) | Interpretation |
|---|---:|---|
| `V / n` | `0.03373` (3,551,230 visits) | 29.6× fewer visits than bytes |
| `D` mean / block | `3,619.0` | matches W1/W2 exactly |
| `Lambda` mean / block | `153.05 KiB` | matches W1/W2 exactly |
| `P_unlab` (slope-only pieces) | `681,671` | unlabelled `Ψ_X` permutation pieces |
| `P_label` (word-labelled pieces) | `762,352` | matches W2 `762,356` (within 4 wrap pieces) |
| Label-split overhead | **`10.58%`** | 10.6% of SPI pieces share slope `+1` across distinct words |
| `E_fwd / r` | **`1.8382`** | matches W2 `1.8383` |
| `N_pref_iv / r` | **`1.7422`** | distinct prefix intervals across `[0, n)` |
| `shared_pref_psi / r` | **`0.9039`** | exact identity: `1.0000 + 1.7422 − 0.9039 = 1.8383` |
| `thin_cell_share` (`w ≤ 16`) | **`62.73%`** | 37.27% of forward cells lie in thick runs (`w > 16`) |
| `patricia_ub / r` (`2D − 1`) | **`0.1109`** | compacted prefix trie is 15.7× smaller than `N_pref`, ~94% unary chains |
| `single_fwd` / `single_bwd` | **`0.9075` / `0.9296`** | matches W1 I4 exactly |
| `stop_fwd / r` | `0.0977` | non-single or sep or `p`-containing psi-pieces |
| `non_jumped / r` (free forest) | **`0.5000`** | half a run per block even if single-run forest were free |
| **Two-level `punct → ','` LB** (12 blk) | **`5.0342 r`** | **REFUTED:** 2.7× worse than 1-level `1.849 r` |

---

## 3. New Alternative Factorization: Byte-Class Schur Complement (BCSC)

### Algebraic Duality

Let `Y_c = F_c ∪ {LF(p)} = {y ∈ [0, n) : F[y] = c} ∪ {LF(p)}`. Then **every single one of the
other 255 `F`-buckets `F_b = [C[b], C[b+1])` (split at `LF(p)` if inside) is 100% disjoint from
`Y_c`**, simultaneously in **both**:

- **`BCSC-LF`** (backward words): start from `(dom = s_j, img = lfst_j, w = len_j, word = [b_j])`.
- **`BCSC-Psi`** (forward words): start from `(dom = lfst_j, img = s_j, w = len_j, word = [b_j])`.

Eliminating a bucket `bk` composes every incoming `bot` piece landing in `bk` with the outgoing
`top` pieces leaving `bk` by a **two-pointer linear merge** (iterating locally on self-loops
`b → b`). It requires **no run graph (`merge3`)** and **no `827 KiB` random run-record chase
(`dfs2`)**.

### Surprising Structural Discovery (Verified 117/117 + Non-JSON, Zero Unsafe)

Built as an isolated, zero-unsafe Rust crate [`bcsc-kernel/`](bcsc-kernel/) (v1: `src/main.rs`;
v2: `src/bin/v2.rs`) and cross-checked against Python [`scripts/schur_deep.py`](scripts/schur_deep.py):

| Corpus / variant | Blocks | Pooled `r` | `out / r` | `other / r` | `self / r` | `splits / r` | `max_live` | `nonmono` | Exact `T` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `x1` TRAIN `psi dec` | **117** | 7,632,909 | **1.5089 r** | 1.2489 r | 0.1602 r | 0.3653 r | 1.0003 r* | **0*** | **117/117** |
| `x1` TRAIN `psi inc` | **117** | 7,632,909 | **1.5416 r** | **1.1128 r** | 0.3290 r | 0.3922 r | — | — | **117/117** |
| `x1` TRAIN `lf dec` | **117** | 7,632,909 | **1.5420 r** | 1.2489 r | 0.1933 r | **0.2254 r** | 1.0003 r* | **0*** | **117/117** |
| `records` (non-JSON, `,`) | 3 | 2,392,369 | **0.9993 r** | **0.9233 r** | 0.0721 r | 0.0016 r | 1.000 r* | **0*** | **3/3** |
| `random` (incompressible, `,`) | 3 | 1,984,310 | **1.0040 r** | **0.9806 r** | 0.0194 r | 0.0039 r | — | — | **3/3** |
| `text-x8` (English, `,`) | 2 | 431,243 | 1.9880 r | 1.7911 r | 0.1425 r | 0.4218 r | — | — | **2/2** |
| `text-x8:0` (English, `' '`) | 1 | 257,409 | **1.575 r** | **1.142 r** | — | 0.301 r | 1.000 r | **0** | **1/1** |

*(\*`max_live` and `nonmono` checked on the 12-block `x1` sample + `text:0` + `records:0`.)*

Key findings:
1. **Strictly monotone shrinkage (zero fill-in):** on every single sampled block, `|live|`
   decreases monotonically across all ~255 byte-elimination passes (`51,184 → 5,253` on `x1:0`).
   This follows from the common-refinement bound: eliminating a non-self-looping bucket replaces
   `s + t` pieces by at most `s + t − 1`.
2. **Beats both forward and backward trie event counts:** `1.509 r` (`psi dec`) vs `E_fwd = 1.838 r`
   (`−18%`) and `E_bwd = 3.500 r` (`−57%`).
3. **Bypasses `N_frag`/`N_pref` on high-entropy inputs:** on `records` and `random`, every
   width-1 edge composes once (`0.999 r` / `1.004 r`, hitting the exact `n − V` minimum).
4. **Duality invariant verified:** `other/r` is identical for `LF` and `Psi` (`1.2489 r`).

### E1 Refutation (Cachegrind, i9 Geometry, Safe Rust)

Full E1 summary in [`out/e1-bcsc-summary.json`](out/e1-bcsc-summary.json) (`x1` TRAIN `0, 37, 73, 90`):

| Build | `Ir/r` | `misp/r` | `L2rm/r` (256K) | `L3rm/r` (2M) | Issue ms x1 | Central [lo, hi] ms x1 | ns/run |
|---|---:|---:|---:|---:|---:|---:|---:|
| v1 `psi dec` (with flatten+dedup) | 1273.4 | 7.091 | 3.264 | 0.860 | 1014.8 | **1784.1** [1466.9, 2757.4] | 114.74 |
| v1 `psi inc` (with flatten+dedup) | 1311.0 | 7.145 | 3.520 | 0.803 | 1044.7 | **1825.5** [1506.5, 2734.3] | 117.41 |
| v1 `psi inc` (no flatten) | 1145.0 | 3.747 | 2.818 | 0.672 | 912.4 | **1430.3** [1169.4, 2191.0] | 91.99 |
| v1 `lf dec` (with flatten+dedup) | 1290.0 | 6.505 | 3.584 | 0.902 | 1028.0 | **1793.2** [1452.7, 2814.2] | 115.32 |
| **v2 `dec` (no-live + radix, rope)** | **664.3** | **1.812** | **2.145** | **0.762** | **529.4** | **905.5** [660.8, 1767.7] | **58.24** |
| **v2 `inc` (no-live + radix, rope)** | 675.0 | 1.821 | 2.199 | 0.755 | 537.9 | **917.2** [671.1, 1771.3] | 58.99 |
| **v2 `inc` (no-live + radix, no-rope)** | 653.4 | 1.837 | 2.148 | 0.734 | 520.7 | **893.9** [654.2, 1724.2] | 57.49 |

*(Note: `v2` eliminated v1's `live[pid]` random indirection via per-`dom_bk` slabs + 257-byte
L1-resident `eliminated[]` bitmap, and replaced `quicksort` with insertion sort ≤ 32 + 2-pass
10-bit LSD radix sort — cutting `Ir/r` by **48%** and mispredicts by **74%**, yet still **2.4×
slower than W2's `merge3 + dfs2`**!)*

### Why BCSC Fails Cost (Even at Its Idealized Zero-Miss Floor)

The binding wall is **not** event count (BCSC beats `dfs2` on events: `1.509 r` vs `1.838 r`) —
it is **sorting + 256-way bucket scatter + dual `in_q`/`out_q` working set**:

1. **Irreducible floor (`BCSC-floor`, 0 misses, 0 mispredicts):**
   - Run ingest + initial bucket scatter (`1.0 r`): `~17.5 ms x1` (W2 `merge3` 22-Ir floor)
   - Intra-bucket ordering of cross-bucket arrivals (`1.113 r = 17.3 M` x1, even at `2.0 ns/record`,
     below MODEL's `2.85–4.1 ns` radix floor): **`34.6 ms x1`**
   - Linear merge + emit (`1.509 r = 23.5 M` x1, 20 Ir/output × `0.05125 ns/Ir`): **`24.1 ms x1`**
   - Word flattening + `D` dedup (`1.55 M` pieces / `0.86 M` words): **`≥ 6.0–15.0 ms x1`**
     (hash intern at 65 ns would be `56 ms`!)
   - **Total zero-miss floor: `82.2–91.2 ms x1`**, already exceeding both `77.05 ms` (1.0×) and
     `53.83 ms` (checked).
2. **Working set exceeds the 2 MiB L3 share:** `v2`'s dual queues (`in_q` 24 B + `out_q` 16 B)
   plus `rope` (8 B) total `~3.2 MiB` before the fresh output buffer (`0.88 MiB`), explaining
   `L3rm = 0.75–0.76/r`.
3. **Implementation bugs caught by cross-checking (preserved for honesty):**
   - First `bcsc-kernel` v1 draft omitted `live[pid].w = 0` tombstone when consuming `out_q[bk]`
     and omitted `img_bk != inc.dom_bk` when pushing newly formed self-loops, causing `8.1 r`
     double-counting; fixing both matched Python's `1.509 r` exactly on 117/117 blocks.
   - First `SPI.lean` draft set `keepF = isX[ψ[i]]` instead of `keepF = isX[i]` (off by 1 shift
     of the separator byte); fixing it yielded `schur_eq_ref = true` on all valid cases.

---

## 4. Synthesis & Reopen Conditions

With W2 (`spi-cell-kernel`, `spi-forest-kernel`, `spi-consumer`, `spi--check`) and this work
(`SPI.lean`, 117-block census, two-level nested SPI, BCSC-v1/v2/floor), **all four distinct
exact SPI constructor paradigms are now closed or bounded above the `77.05 ms x1` budget**:

1. **Backward fragment/cell induction** (`3.500 r`): closed (W1 I2).
2. **Forward prefix-trie / sorted-bucket / run-graph DFS** (`1.838 r`): closed (W2 `K-ii`, `K-iii`, `merge3 + dfs2`, `355–777 ms x1`).
3. **Two-level nested separator parse (`punct → ,`)** (`≥ 5.034 r`): closed (this work).
4. **Byte-Class Schur Complement / IET elimination** (`1.509 r`, `0.999 r` on `records`, `nonmono = 0`):
   closed on cost (v2 E1 `905.5 ms x1`, zero-miss floor `82.2–91.2 ms x1` > `77.05 ms` budget).

**Last surviving reopen condition:** an algorithm that avoids **both** `r`-sized random
run-table lookups **and** `Ω(r)` cross-bucket re-sorting (i.e., emits the exact `WordIET` in
`≤ 67.5 Ir/run` checked / `≤ 96.7 Ir/run` 1.0× **all-in** including front, ordering, word
materialization, and malformed-input guards, within `≤ 1.12 MiB` live working set beside the
`0.88 MiB` fresh output). By our `absent_sep_singleton` reduction, worst-case `O(D + P)`
independent of `r` is mathematically impossible for any exact generic SPI constructor.

---

## 5. Witness Commands (from repo root)

```sh
# 1. Lean 4.37.1 proofs + executable adversarial suite (zero sorry, zero warnings)
lean research/spi-algebraic-reductions/lean/SPI.lean

# 2. Build bcsc-kernel (v1 + v2) into an isolated scratch target dir
CARGO_TARGET_DIR=$S/bcsc-target cargo build --release --manifest-path research/spi-algebraic-reductions/bcsc-kernel/Cargo.toml

# 3. 117/117 x1 TRAIN exactness (psi dec, psi inc, lf dec) + non-JSON controls
$S/bcsc-target/release/bcsc-kernel $S/uc/data x1 psi dec check $(seq 0 116)
$S/bcsc-target/release/v2 $S/uc/data x1 dec check $(seq 0 116)
$S/bcsc-target/release/bcsc-kernel $S/uc/data records psi dec check 0 1 2
$S/bcsc-target/release/bcsc-kernel $S/uc/data random psi dec check 0 1 2
$S/bcsc-target/release/bcsc-kernel $S/uc/data text psi dec check 0 4

# 4. Full 117-block TRAIN census + two-level nested parse + BCSC sample
python3 research/spi-algebraic-reductions/scripts/nested_census.py --data $S/uc/data --out research/spi-algebraic-reductions/out/train117-summary.json
```

Raw captures (`x1` verified against `x1.sha256`: 933 files, 0 bad), Rust target dirs, and raw
Cachegrind `.out` files remain in scratch outside git. All scripts, Lean source, Rust kernel
source, and compact JSON/text outputs are committed under `research/spi-algebraic-reductions/`.
