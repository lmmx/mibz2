# Alphabet-DAG literal-chain contraction and co-lexicographic monotonicity

**STOP on post-wiring construction.** The [24 December audit](AUDIT.md)
checks both predicates and their different memory costs. In particular
the strict ordered rule cuts 42.42% of held visits. The packed
implementation gets 45.18% by relaxing the rule after nonliteral
commands. Its acquisition exceeds even the optimistic budget.
No production change or physical run.

Investigation `permutation-product-discovery--alphabet-dag-literal-contraction`.

## Summary of results

### 1. Generalized equal-word monotonicity & exact co-lexicographic `LF`-iterate law

Generalizes `LeanBwt.LiteralMonotone.psi_m_strictMono_on_literal_bucket` (`t = 1`) to return words of **arbitrary length `t ≥ 1`** and explains the descent asymmetry left open in `2026-12-22-psi-closure-decay.md`:

- **Theorem (`psi_m_strictMono_of_eq_return_word`):** If `k < k'` in `S` share the exact same return word `w(k) = w(k')` (any length `t ≥ 1`), then `Ψ_m(k) < Ψ_m(k')` (and `LF(Ψ_m(k)) < LF(Ψ_m(k'))`).
- **Theorem (`colex_lf_pow_iff`):** If `y = Ψ_m(k)` and `y' = Ψ_m(k')` agree on their last `d` bytes and differ at offset `d` from the end, then `LF^{d+1}(y) < LF^{d+1}(y') ↔ rev(w_k)[d] < rev(w_{k'})[d]`. At `d = 0`, `L(y) < L(y') ↔ last(w_k) < last(w_{k'})`.
- **Counterexamples (caught by `verify_theorems.py`):**
  - `d = 0` orders `L(Ψ_m)` / `LF(Ψ_m)`, not raw row index `Ψ_m`: `L = (1, 0, 0), S = {0, 1}, k = 0, k' = 1`, `w = (0,)` vs `(0, 1)`, `Ψ_m(0) = 1 > 0 = Ψ_m(1)` while `LF(1) = 0 < 2 = LF(0)`.
  - `d ≥ 1` orders `LF^{d+1}`, not `LF`: `L = (1, 0, 0, 0, 0), S = {1, 3}, k = 1, k' = 3`, `w = (0, 0)` vs `(0, 1, 0)`, `LF(Ψ_m(1)) = 2 > 0 = LF(Ψ_m(3))` while `LF^2(Ψ_m(1)) = 1 < 4 = LF^2(Ψ_m(3))`.
  - Proper suffix can either ascend (`L = (0,1,0,0), S = {0,2}, w = (0,)` vs `(0,1,0)`) or descend (`L = (1,0,0,0), S = {1,2}, w = (0,)` vs `(0,1,0)`).
- **Exact census (533 real blocks, 89.3M same-`F` pairs, 0 violations):**
  - Wikidata Open (233): `lit-lit` `0 / 21,571,902` (0.00%); `mixed` `81,337 / 165,549` (49.13%, 95.3% `last_diff`, 0 `earlier_rev_diff`, 3,834 `proper_suffix`); `nonlit-nonlit` `112,142 / 4,810,625` (2.33%, 95.7% `last_diff`). **95.42%** of adjacent same-`F` non-literal pairs share the **exact same return word `w`**.
  - Distinct `c00` (150): `lit-lit` `0 / 24,157,384`; `mixed` `76,878 / 154,107` (49.89%, 97.0% `last_diff`); `nonlit-nonlit` `136,913 / 7,456,146` (1.84%, 95.5% `last_diff`). **96.32%** share exact `w`.
  - Distinct `c07` (150): `lit-lit` `0 / 24,137,165`; `mixed` `80,425 / 161,351` (49.84%, 96.7% `last_diff`); `nonlit-nonlit` `139,825 / 6,881,465` (2.03%, 95.2% `last_diff`). **95.91%** share exact `w`.

### 2. Alphabet-DAG literal-chain contraction (`dagOrderElim` / `dagOrderElimLitIn`)

Given a ranking `ρ : α → ℕ` (a total order `π` on the 256 bytes, `order-frozen.tsv`, learned once on Wikidata Open blocks `0..117` via Eades–Lin–Smyth + insertion local search):

- Delete non-`mark` forward-literal rows `v ∈ S` with `ρ(L(v)) < ρ(F(v))` (optionally also requiring `LF(v) ∈ S` for `dag_lit`, or adding any finalized non-literal trailing literal `v ≠ mark` for `dag_all` since non-literal rows are never deleted).
- The strict rule raises L-rank at every hidden row. The packed rule uses a zero level at nonliteral arrivals. Both preserve a survivor on every cycle as proved in `AlphabetDagElim.lean`.
- **Top asymmetric bigrams (Wikidata train `0..117`):** `'-'→'4'` (131,424 vs 30,280), `'t'→'"'` (37,873 vs 2,806), `'u'→'0'` (31,956 vs 3). Self-loops are only **4.25%** of `m` (`3.73–3.93%` on distinct).
- The [matched check](AUDIT.md) uses every source link and the marked start on the entire panel. The earlier strict census checks three starts.

| Corpus | `fwdLit` | `bip_lit` | `oracleAlt_all` | `dag_lit K=3` | Strict K=3 | Packed K=3 | Ordered + self K=∞ |
|---|---:|---:|---:|---:|---:|---:|---:|
| Wikidata held (116) | 81.18% | 19.70% | 43.34% | 35.97% | 42.42% | 45.18% | 44.58% |
| Distinct `c00` (150) | 76.30% | 17.66% | 41.87% | 32.42% | 41.25% | 44.55% | 43.10% |
| Distinct `c07` (150) | 77.68% | 18.02% | 42.44% | 33.30% | 41.93% | 45.22% | 43.85% |

- Static vs per-block DAG gap on held-out 116 (ordered `dag_all`): `42.92%` vs `43.97%` (**+1.05 pp**).
- **99.8% of unbounded gain sits in `K ≤ 4` (`≤ 5 B`):** Wikidata held-out ordered `dag_all`: `K=1` 32.02%, `K=2` 40.31%, `K=3` 42.42%, `K=4` 42.85%, `K=7` 42.92%, `K=∞` 42.92%.
- **64-bit inline packed edge** (`target:20b | is_nl:1b | len/elen | bytes/code`) holds **100.0%** of `K=3` chains with zero dictionary minting and shrinks `8B * m'` to **0.730–0.740×** of baseline `6B * m`.
- **Closure decay confirmed:** contracted `Ψ_{S'}` descent rate rises `0.80% → 3.32%` (`K=1`) → `5.04%` (`K=2`) → `5.50%` (`K=3`) → `6.01%` (`+self`).
- **Band-level structure (`check_band_compose`):** eligible pulls inside `D2` literal bands (mean `85.07` rows) form only **936** contiguous runs/block (**45.15 rows/run**), **1,337** `(elig & F-bucket)` runs/block (**31.61 rows/run**), and **4,028** `(elig & target band)` runs/block (**10.49 rows/run**).

### 3. Pinned-core constructor + consumer measurements (`taskset -c 1`, Xeon @ 2.00 GHz, 2 MiB L2)

Original screen, superseded for fresh-call decisions by [the audit](AUDIT.md). Ratios anchored to `W0_base_u32 = 1.14–1.19 ns/m` vs S* `0.294 ns/m` (`~0.256×`). Saving ceiling anchored to `1.93 ns/m` per 100% cut (`0.872 ns/m` at 45.18%).

- **`W1_base_u64`** (4B→8B write): `+0.093 ns/m` (`+0.024` i9-anchored).
- **`W2_order_only_u64`** (descending-`π` bucket order): `+0.229 ns/m` (`+0.059` i9-anchored).
- **`W3_order_bitset_noG`** (u64 bitset + serial `hits`): `+2.191 ns/m` (`+0.561`); without serial sum (`W3b`): `+0.837 ns/m` vs W2; with `u8` tag (`W3a`): `+1.273 ns/m` vs W2.
- **`W4_dag_branchy`** (u64 bitset + conditional `edges[v]` gather): **`+4.442 ns/m` (`+1.138` i9-anchored, `1.30×` over `0.872` ceiling)**.
- **`W4a_u8_dag_k3`** (u8 table, no NL pass): `+3.056 ns/m` vs W0 (**`+0.783` i9-anchored** — barely under `0.872` *before* NL pass and uncompacted chase penalty).
- **`W5_dag_branchless`** (unconditional `edges[v]` gather): `+6.509 ns/m` (`+1.667` i9-anchored — worse than branchy).
- **`M2_bip_merge_q`** (2-pointer merge directly into `q[c]`, zero `edges[v]` read, zero bitset, zero `π` order): `+1.993 to +2.333 ns/m` (`+0.559 to +0.604` i9-anchored = **`1.87–2.06×`** over `0.288–0.309` ceiling).
- **`M3/M4_dag_k3_merge`** (2-pointer merge, no bitset): `+4.747 to +7.065 ns/m` (`+1.333 to +1.931` i9-anchored = **`2.00–2.32×`** over ceiling).
- **Consumer (`bench_dag`):**
  - Uncompacted `A1_dag_all3` (`910.9 KiB/block`): `chase1` `-20.6%` (`-1.245 ns/m`), `chase+emit` **flat** (`-0.033 ns/m` Wikidata, `-0.448` `c00`, `-0.065` `c07`) due to `2×` footprint and 50/50 `is_nl` branch.
  - Compacted `A3_dag_all3_cp` (`499.4 KiB/block`, `0.73×` of `6B*m`): `chase1` **`-33.6%`** Wikidata (`-2.033 ns/m`), **`-35.0%`** `c00` (`-3.014 ns/m`), **`-25.9%`** `c07` (`-2.217 ns/m`), `chase+emit` `-1.175 to -1.510 ns/m`, **but** compaction adds `+3.56 to +7.84 ns/m` VM (`+0.91 to +2.01` i9-anchored).

## Verdict & reopen conditions

**STOP** on post-wiring `dagOrderElim`. The 45% static contraction is real, exact, and beats `oracleAltElim` on every corpus, but every tested post-wiring constructor exceeds or nearly exhausts the `0.872 ns/m` chase+spelling ceiling. Reopen only if:
1. A mechanism removes `m` **before Pass 1 / induction** (touching `pass1 + wire + chase + spell`), or
2. A SIMD/AVX2 gather over the `45.15`-row/run `LitIv` segments drives construction well below `0.35 ns/m` i9, or
3. A compact (`≤ 4 B`) encoding avoids both the `911 KiB` footprint doubling and the `O(m)` compaction pass.

## Reproduce

```sh
python3 research/permutation-product-probes/alphabet-dag-literal-contraction/verify_theorems.py
cargo run --release --bin alphabet-dag-literal-contraction --manifest-path research/permutation-product-probes/alphabet-dag-literal-contraction/Cargo.toml -- <CORPUS_CACHE>
taskset -c 1 cargo run --release --bin bench_dag --manifest-path research/permutation-product-probes/alphabet-dag-literal-contraction/Cargo.toml -- <CORPUS_CACHE>
taskset -c 1 cargo run --release --bin dissect_dag --manifest-path research/permutation-product-probes/alphabet-dag-literal-contraction/Cargo.toml -- <CORPUS_CACHE>
taskset -c 1 cargo run --release --bin merge_dag_bench --manifest-path research/permutation-product-probes/alphabet-dag-literal-contraction/Cargo.toml -- <CORPUS_CACHE>
```

`<CORPUS_CACHE>` contains `windows/w00.bin..w11.bin` and `distinct/{c00,c07}.bin` extracted verbatim from `origin/bench-data`.
`AlphabetDagElim.lean` passed Lean 4.37.1 with warnings fatal. The [audit](AUDIT.md) gives the commands and an untimed replay. Running the census directly rewrites its order file. Use a disposable export with the original input files to compare it.
