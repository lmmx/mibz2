# Pre-registered predictions: Schur-complement strip-only induction (`schur-strip-complement`)

Claim: `permutation-product-discovery--schur-strip-complement`
Mechanism: `strip-complement-excursion-iet`
Parent commit: `0164e72d0a7fc7e0924d649e4dd2917b80239f30`

## Question

For a BWT column `L : [n] -> Sigma` partitioned into retained rows `S` (`|S| = m`) and thick
L-run strips `T = [n] \ S` (`|T| = n - m`, `s` disjoint L-intervals with F-images `I_j = LF(t_j)`),
De Morgan's law yields the exact partition depending **only on `T` and `LF(T)`**:

- `U = T ∩ LF(T)` (internal strip-to-strip rows, width `|T| - m_nl`)
- `A = LF(T) \ T = S ∩ LF(T)` (non-literal entry doors in `S`, width `m_nl`)
- `T_out = T \ LF(T) = T ∩ LF(S)` (strip exit doors mapping under `Psi` to `B = S ∩ Psi(T)`, width `m_nl`)
- `S_lit = [n] \ (T ∪ LF(T)) = S ∩ LF(S)` (forward-literal rows, width `m - m_nl`)

The first-return map `Psi_S : S -> S` factors as the exact Schur complement:

`Psi_S = Psi_SS ⊔ (Psi_TS ∘ Psi_TT* ∘ Psi_ST)`

where `Psi_SS : S_lit -> S \ B` is strictly monotone on every F-bucket (emits 1 byte `F(x)`), and
`Psi_TT* : T_in -> T_out` (equivalently `LF_TT* : T_out -> T_in` in Open's backward orientation)
depends solely on the `s` strips and their F-images, computable by a **Pure-T auxiliary `WordIET`**
whose terminals are `A` (on side 0) and `T_out` (on side 1), with `removed_sum = |U| = n - m - m_nl`
instead of Open's `removed_sum = n`.

We ask:
1. Does Pure-T strictly reduce `init_nodes`, `steps`, `puts`, `put_bytes`, `final_nodes`, or
   **total paid online construction cost** (including the O(s) sweep constructing `A` and `T_out`
   and the wiring bridge for `S_lit` + `A` -> `B`) compared to Open's auxiliary `WordIET`?
2. What exact fraction of Open's `steps`, `equal`, `bot_wins`, `top_wins`, `puts`, `init_nodes`,
   and `final_nodes` are pure `S_lit` traffic vs irreducible `T`-excursion work?
3. How do all quantities shift on the harder **distinct Wikidata** blocks (`c00`, `c03`, `c07` from
   `origin/bench-data:prefix/wikidata-20261214/`, `m/n ≈ 0.22–0.24` vs benchmark `0.127`)?
4. Is there a **second** algebraic collapse inside Pure-T itself (e.g., direct `U`-interval
   composition, self-closed cycles inside `T`, or 1-step `T_in ∩ T_out` bypasses)?

## Pre-registered falsifiable predictions (before seeing any 233-block or distinct data)

- **P1 (Exactness):** Pure-T Schur complement matches ground-truth `Psi_S` and every return word
  (and decoded text + CRC-32/BZIP2) on 100% of exhaustive small permutations/BWTs (including
  periodic/multi-cycle blocks and primary-inside-strip blocks), 233/233 Wikidata Open blocks, and
  100% of Open-shaped blocks in `c00`, `c03`, `c07`.
- **P2 (Width removed):** `removed_sum(Pure-T) = |T ∩ LF(T)| = n - m - m_nl` is **14–16% smaller**
  than Open's `removed_sum = n` on benchmark Wikidata (`m/n = 0.127`, `m_nl/m = 0.184` -> `~15.0%`),
  and **26–30% smaller** on distinct Wikidata (`m/n ≈ 0.23`, `m_nl/m ≈ 0.23` -> `~28%`).
- **P3 (Node count / fragmentation risk):** Pure-T's `init_nodes = s + |intervals(A)| + |intervals(T_out)|`
  could be **smaller** than Open's `init_nodes` (7,738 on Wikidata) because `S_lit` gaps vanish —
  **OR larger** if `T` and `LF(T)` cross frequently (`|intervals(T \ LF(T))| > #L_gaps`). Prediction:
  `|intervals(A)| + |intervals(T_out)|` will be **within 0.6×–1.5×** of Open's `#L_gaps + #F_gaps`
  (4,498), NOT collapsing by > 2×.
- **P4 (Step count and `puts`):** Pure-T removes Open's `(S_lit, S_lit)` steps (`word = []` vs
  `word = []`), so `steps(Pure-T) < steps(Open)` by at least **10%** on Wikidata and **15%** on
  distinct blocks, while **`puts(Pure-T)` equals `puts(Open)`** (or is within ±5%), because `S_lit`
  gaps contribute zero non-empty concatenations.
- **P5 (Constructor price gate):** Using the repository's measured 10T unit prices (`i9-floors.json`:
  `elim_construct` 11.54 ns/strip, `elimination` 10.86 ns/step, `elim_seal` 11.54 ns/band, `wiring`
  0.294 ns/row), Pure-T advances to an online Rust prototype benchmark only if its **modeled net
  CPU saving** (including the O(s) `T ∪ LF(T)` sweep and any new `S_lit` wiring cost) is **≥ 3%**
  of the decoder (≥ 7.2 ms CPU ×1, or ≥ 29 ms CPU ×4). If `puts` are unchanged and `steps` drop by
  < 25%, record the exact structural bound and STOP.

## Scope

- Read-only against `src/`; no production edits, no i9 queue entry, no release contact.
- Owned directory: `research/permutation-product-probes/schur-strip-complement/`.
- Reproducible corpora from `origin/bench-data` (`21f17ee6f953542e4b5af5fb3642739f47c90245`):
  - `windows/wikidata-20261019/` (12 windows, 233 Open blocks, `wikidata.bz2` SHA-256 `82f65ace...`)
  - `prefix/wikidata-20261214/c00.bin`, `c03.bin`, `c07.bin` (distinct blocks, start/mid/end).
