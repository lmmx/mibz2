# Schur-complement strip-only induction (`Schur-T`) and the irreducible `puts` law

**Operation:** De Morgan strip-only factorization of Open's auxiliary `WordIET` (`Psi_S = Psi_SS ⊔ Psi_TS ∘ Psi_TT* ∘ Psi_ST`). **Disposition:** **STOP** as a paid constructor (exact conservation laws and structural bound retained). Not a decoder speed claim; zero `src/` edits, no i9 queue entry.

## Contract

For any BWT column `L : [n] -> Sigma` partitioned into retained rows `S` (`|S| = m`) and `s` disjoint monochromatic `L`-run strips `T = [n] \ S` with `F`-images `LF(T)`, define purely from `T` and `LF(T)`:

- `A = LF(T) \ T = S ∩ LF(T)` (non-literal entry doors, size `m_nl`),
- `T_out = T \ LF(T) = T ∩ LF(S)` (strip exit doors mapping under `Psi` to `B = S ∩ Psi(T)`, size `m_nl`),
- `S_lit = [0, n) \ (T ∪ LF(T)) = S ∩ LF(S)` (forward-literal rows, size `m - m_nl`).

`Schur-T` runs `WordIET` on `V = T ∪ LF(T)` with `top = [T_out] ++ [A ⊔ T]`, `bot = [A] ++ [T_out ⊔ LF(T)]`, and `remaining = |T| + m_nl`.

## Exact theorems verified (0 violations)

Verified on **895/895** tiny exhaustive checks, **1,071/1,071** random BWTs, **167/167** periodic BWTs, **2/2** explicit `self_close` fixed-point strips, **233/233** Wikidata Open blocks (matching `block-costs.tsv` identically), and **600/600** distinct Open-shaped blocks (`c00`, `c03`, `c07` from `origin/bench-data` `21f17ee6f953542e4b5af5fb3642739f47c90245`).

1. **Theorem A:** `Open.steps - SchurT.steps = Open.empty_both = Open.final_lit`.
2. **Theorem B:** `puts`, `put_bytes`, `put_over15`, `put_long_gt8`, `empty_one`, `self_close`, and per-branch `put` counts (`bot_wins`/`top_wins`/`equal`) are identically equal between `Open` and `Schur-T`.
3. **Theorem C:** `SchurT.empty_both = 0` unconditionally.
4. **Theorem D:** Removing all 1-step excursions `T_in ∩ T_out` (2-byte words: 17.59% of `m_nl` on Wikidata, 22.52% on distinct) removes `empty_one` steps only (`-659.8` / `-1,121.0` per block) and leaves `puts` and `put_bytes` strictly unchanged.

*(Proposed Lean 4 statements recorded in the journal; no Lean toolchain in this VM.)*

## Measured counts and paid constructor gate

| Metric (per-block mean) | Wikidata Open | Wikidata Schur-T | Distinct Open | Distinct Schur-T |
|---|---:|---:|---:|---:|
| `init_nodes` | 7,738.1 | 5,204.4 (0.673×) | 8,739.2 | 6,620.7 (0.758×) |
| `steps` | 11,454.8 | 9,534.7 (0.832×) | 14,926.5 | 12,641.6 (0.847×) |
| `empty_both` | 1,920.1 | 0.0 | 2,284.9 | 0.0 |
| `empty_one` | 2,462.8 | 2,462.8 (1.000×) | 4,429.8 | 4,429.8 (1.000×) |
| `puts` / `put_bytes` / `over15` | 7,071.9 / 141,237 / 1,688.1 | identical | 8,211.8 / 115,992 / 1,666.4 | identical |
| `final_nodes` | 3,502.6 | 1,582.5 (0.452×) | 5,334.7 | 3,049.8 (0.572×) |
| VM zero-alloc `sweep+build+elim` | 223.28 µs | 239.92 µs (**1.075×**) | 259.01 µs | 311.87 µs (**1.204×**) |
| VM `elim`-only | 136.66 µs | 109.93 µs (**0.804×**) | 177.42 µs | 145.52 µs (**0.820×**) |

Even removing **all** excursions of length `1..=4` (`Rem<=step4`: **39.92%** of `m_nl` on Wikidata, **53.16%** on distinct) leaves **100.00% of `over15` puts untouched** and cuts `puts` by only 2.94% / 6.93% (`put_bytes` −0.47% / −1.51%) while splitting strips (+7.5% / +15.2%).

## Design rule / reopen condition

- Open's implicit `x < s.from` / `x < s.to` gap construction is strictly cheaper than an explicit `O(s)` `T_dom \ T_img` set-difference sweep (`32.1` / `43.9 µs` sweep + merge-build delta vs `26.7` / `31.9 µs` `elim` win).
- The `S_lit` runs in `[0, m)` are only `360.1` (`433.5` F-bucket split) on Wikidata, **not** `1,920.1`, because `T_out` rows sit between `S_lit` rows in `[0, n)` and generate `L`-order queue-rank skips (`Psi(T_out) = B`) during wiring.
- Reopen only for a mechanism that directly removes **long-excursion (`k ≥ 5`) `puts`** or (on distinct blocks) eliminates **`empty_one` moves (29.7% of all Open steps)** *without* an explicit `O(s)` interval-diff pass.

Evidence: `docs/journal/2026-12-23-schur-strip-complement.md`, `research/permutation-product-probes/schur-strip-complement/`.
