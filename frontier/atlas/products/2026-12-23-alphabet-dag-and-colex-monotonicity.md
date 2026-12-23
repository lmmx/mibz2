# Alphabet-DAG literal-chain contraction and equal-word / co-lex monotonicity

**Operation:** exact static 256-byte alphabet-DAG literal-chain contraction (`dagOrderElim` / `dagOrderElimLitIn`, `K=3` with 64-bit inline packed edges) and generalized equal-word / co-lexicographic `LF`-iterate law.
**Disposition:** mathematical discovery + exact census on 533 real blocks (`233` Wikidata Open, `150` distinct `c00`, `150` distinct `c07`); **STOP** on post-wiring realization (constructor cost exceeds or nearly exhausts the chase+spelling ceiling on every tested form). No `src/` change, no i9 queue entry.
**Claim:** `permutation-product-discovery--alphabet-dag-literal-contraction`.
**Evidence:** `research/permutation-product-probes/alphabet-dag-literal-contraction/` (`README.md`, `PREDICTION.md`, `AlphabetDagElim.lean` draft, `verify_theorems.py`, `order-frozen.tsv`, `findings.tsv`, `results-*.txt`); journal `docs/journal/2026-12-23-alphabet-dag-literal-contraction.md`.

## 1. Equal-word monotonicity & co-lex `LF`-iterate law (extends `2026-12-22-closure-decay.md`)

- **Equal-word strict monotonicity:** for any `k < k'` in `S` with identical return word `w(k) = w(k')` (any length `t ≥ 1`), `Ψ_m(k) < Ψ_m(k')` and `LF(Ψ_m(k)) < LF(Ψ_m(k'))`.
- **Co-lex `LF`-iterate law:** if `y = Ψ_m(k)` and `y' = Ψ_m(k')` agree on their last `d` bytes and differ at offset `d` from the end, `LF^{d+1}(y) < LF^{d+1}(y') ↔ rev(w_k)[d] < rev(w_{k'})[d]` (`d = 0`: `L(y) < L(y') ↔ last(w_k) < last(w_{k'})`).
- **Counterexamples:** `d = 0` orders `L(Ψ_m)` / `LF(Ψ_m)`, not raw row index `Ψ_m` (`L=(1,0,0), S={0,1}, k=0, k'=1`); `d ≥ 1` orders `LF^{d+1}`, not `LF` (`L=(1,0,0,0,0), S={1,3}, k=1, k'=3`).
- **Resolves `psi-closure-decay`'s descent asymmetry (533 blocks, 89.3M same-`F` pairs, 0 violations):** `nonlit-nonlit` descends only 1.84–2.33% because **95.42% (Wikidata) / 96.32% (`c00`) / 95.91% (`c07`)** of adjacent same-`F` non-literal pairs share the exact same return word `w`. Mixed pairs descend 49.13–49.89%, with **95.3–97.0%** caused by `last(w)` differing (`d = 0`).

## 2. Static alphabet-DAG contraction (`dagOrderElim`)

One frozen 256-byte permutation `π` learned on Wikidata Open blocks `0..117` (`order-frozen.tsv`) deletes non-`mark` forward-literal rows with `ρ(L(v)) < ρ(F(v))` (plus any finalized non-literal trailing literal `v ≠ mark` for `dag_all`, since non-literal rows are never deleted). Cycle-hitting holds unconditionally for any ranking `ρ` and any `S`.

| Corpus | `bip_lit` | `oracleAlt_all` | `dag_lit K=3` | **`dag_all K=3` (w/ NL absorb)** | `8B·m'/6B·m` |
|---|---:|---:|---:|---:|---:|
| Wikidata held-out (116) | 19.70% | 43.34% | 35.97% | **45.18%** | **0.761** |
| Distinct `c00` (100/150) | 17.66% | 41.87% | 32.02% | **44.50%** | **0.778** |
| Distinct `c07` (100/150) | 18.02% | 42.44% | 33.34% | **45.25%** | **0.768** |

- Beats `bipartite1Elim` by **2.29–2.52×** and beats global non-local `oracleAltElim` on all three corpora.
- **99.8%** of unbounded gain sits in chains of length `≤ 4` (`≤ 5 B`); `100.0%` of `K=3` pure-literal chains fit inside one 64-bit inline packed edge (`target:20b | is_nl:1b | len/elen | bytes/code`) with zero dictionary minting.
- Static vs per-block DAG gap is only `+1.05 pp` (`42.92%` vs `43.97%`, no NL absorb).
- **Closure decay confirmed:** contracted `Ψ_{S'}` descents rise `0.80% → 3.32%` (`K=1`) → `5.04%` (`K=2`) → `5.50%` (`K=3`) → `6.01%` (`+self`).
- **Band clustering:** eligible pulls inside `D2` literal bands (mean 85.1 rows) form only **936** contiguous runs/block (**45.15 rows/run**) and **4,028** `(elig & target band)` runs/block (**10.49 rows/run**).

## 3. Constructor-first verdict: STOP (post-wiring)

Pinned VM (`taskset -c 1`, Xeon @ 2.00 GHz, 2 MiB L2; i9-anchored at `W0 = 0.294 ns/m`, saving ceiling `0.872 ns/m` at 45.18%):

- `W4_dag_branchy` (u64 bitset + conditional gather): `+4.442 ns/m` VM (`+1.138` i9-anchored, `1.30×` ceiling).
- `W4a_u8_dag_k3` (u8 table, no NL pass): `+3.056 ns/m` VM (`+0.783` i9-anchored, before NL pass and chase penalty).
- `W5_dag_branchless` (unconditional gather): `+6.509 ns/m` VM (`+1.667` i9-anchored).
- `M2_bip_merge_q` (2-pointer merge into `q[c]`, zero `edges[v]` read, zero bitset): `+1.993–2.333 ns/m` VM (`+0.559–0.604` i9-anchored, `1.87–2.06×` over `0.288–0.309` ceiling).
- `M3/M4_dag_k3_merge` (2-pointer merge, no bitset): `+4.747–7.065 ns/m` VM (`+1.333–1.931` i9-anchored, `2.00–2.32×` ceiling).
- Uncompacted `8B` edges (`911 KiB/block`) neutralize `chase+emit` (`-0.033 ns/m` Wikidata); compacted `8B` edges (`499 KiB/block`) cut `chase1` `-33.6% / -35.0% / -25.9%` but compaction adds `+3.56–7.84 ns/m` VM (`+0.91–2.01` i9-anchored).

**Reopen only if:** (1) `m` is cut **before Pass 1 / induction**, (2) a SIMD/AVX2 gather over the `45.15`-row/run segments pushes construction well under `0.35 ns/m` i9, or (3) a `≤ 4 B` encoding avoids both footprint doubling and `O(m)` compaction.

## Lean status

`research/permutation-product-probes/alphabet-dag-literal-contraction/AlphabetDagElim.lean` is an uncompiled draft (no Lean/Lake toolchain in this VM). All statements and counterexamples were brute-forced by `verify_theorems.py`.
