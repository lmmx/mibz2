# Frozen Predictions: Alphabet-DAG Literal-Chain Contraction & Co-Lexicographic Return-Word Monotonicity

**Investigation:** `permutation-product-discovery--alphabet-dag-literal-contraction`
**Frozen before any census or timing run.**

## Mathematical Objects

1. **Co-lexicographic (reverse-word) monotonicity of `Psi_m` (generalizing `LeanBwt.LiteralMonotone`):**
   For any `k < k'` in `S` sharing an `F`-bucket, with return words `w(k), w(k')`:
   - `L(Psi_m(k)) = last(w(k))` (first byte of `rev(w(k))`).
   - Whenever `rev(w(k))` and `rev(w(k'))` disagree at some index `j < min(|w(k)|, |w(k')|)`,
     `Psi_m(k) < Psi_m(k')` iff `rev(w(k))[j] < rev(w(k'))[j]`.
   - Whenever `w(k) = w(k')`, `Psi_m(k) < Psi_m(k')` strictly (zero descents).
   - Every descent of `Psi_m` inside an `F`-bucket must either disagree in `rev(w)` with `rev(w(k)) > rev(w(k'))` or have one `rev(w)` a strict prefix of the other (proper suffix relation).

2. **Alphabet-DAG literal-chain contraction (`dagOrderElim`):**
   Given a ranking `rho : Byte -> 0..255` (a total order `pi` on bytes):
   - **All-in (`dag_all`):** delete `v in S \ {mark}` whenever `Psi(v) in S` and `rho[L(v)] < rho[F(v)]`.
   - **Lit-in (`dag_litin`):** additionally require `LF(v) in S` (so only literal chains merge; no non-literal `WordIET` word is extended or re-minted).
   - **Bounded-chain (`K in {1, 2, 3, 7, 15, inf}`):** during the single descending-`rho` pull sweep (`b = pi[255] .. pi[0]`), when pulling `v` would exceed `K` deleted hops (`K+1` bytes), keep `v` (wait: force `u` or `v` to survive so every emitted literal chain has `<= K+1` bytes; exact cycle-hitting holds because every deleted edge strictly increases `rho`!).
   - **Exactness invariant:** On any cycle of `Psi_m`, no cycle can lie entirely in `E` because `rho(F(x)) = rho(L(Psi(x))) < rho(F(Psi(x)))` cannot hold around a finite cycle. Single-pass descending-`rho` pull resolves every edge without iteration.
   - **Extension with self-loop parity:** Optionally also measure the upper bound when self-loop forward-literal rows `L(v) = F(v)` are included via 1-step parity / alternating elimination inside bucket `a`.

## Frozen Predictions

- **P1 (Co-lex theorem & descent explanation):**
  - 0 violations of the co-lexicographic law across 233/233 Open Wikidata blocks and all Open-shaped blocks in `c00.bin` and `c07.bin`.
  - 0 descents among equal-return-word pairs (`w(k) = w(k')`) in the same `F`-bucket.
  - At least 90% of mixed `(literal, non-literal)` in-bucket descents are accounted for immediately by `last(w(k)) != last(w(k'))`.
- **P2 (Unbounded alphabet-DAG cut vs `bipartite1Elim` 19.79% and `oracleAltElim` 38.1%):**
  - Self-loops (`L(v) = F(v)`) among forward-literal rows are `< 8%` of `m` on Wikidata.
  - One static byte order `pi` trained on Wikidata Open blocks `0..116` removes **>= 40% of `m`** on held-out blocks `117..232` under `dag_all` (beating both `bipartite1Elim` 19.79% and `oracleAltElim` 38.1% with a static 1-byte table!).
  - Under `dag_litin` (never touching non-literal words), it removes **>= 30% of `m`** on held-out blocks.
  - Zero-shot transfer of the SAME Wikidata-trained `pi` to distinct Wikidata blocks (`c00.bin`, `c07.bin`) stays within 6 percentage points of the held-out Wikidata cut.
- **P3 (Bounded chain length `K`):**
  - Even at `K = 1` (2-byte words ONLY, directly comparable to `bipartite1Elim`), descending-`rho` bounded `dag_all` removes **25-35% of `m`** (strictly beating `bipartite1Elim`'s 19.79%).
  - At `K = 3` (words <= 4 bytes, fits in `u32`), `dag_all` removes **>= 38% of `m`**.
  - At `K = 7` (words <= 8 bytes, fits in `u64`), `dag_all` removes **>= 43% of `m`**.
- **P4 (Constructor-first cost check — honest gate):**
  - Measure exact single-pass descending-`rho` pull traffic (cache lines per `m`-row), eligible gather fraction, distinct composed words, and exactness over 3 start rows per block.
  - Measure pinned-core Rust microbenchmark of the pull-form constructor against a replica baseline and check inline-word encoding size (`4B` vs `8B` edges).
  - Gate: do NOT claim a production speedup unless priced net saving (chase + spelling saving minus constructor + inline encoding / L2 spill penalty) beats break-even AND clears 3 ms wall on 10T warm Wikidata x4.
  - Pre-registered expectation: **unbounded `dag_litin` cuts ~35-50% of `m` (~7-10 ms wall gross after wiring), whereas `8B` inline links double `edges` from ~445 KiB to ~890 KiB (or ~450-550 KiB after cutting `m` by 40-50%! — WAIT: cutting `m` by 50% makes `8B * 0.5m == 4B * m`!!)**!
    - **HOLD ON — check that exact size cancellation!** If `m'` <= `0.5 * m`, then an **8-byte `(target: u32, packed_len_and_bytes: u32)`** array (wait: `u32` only holds 3 bytes inline + 2-bit tag, or `u64` = 12 B total? Or `target: 20 bits` + `bytes` in `64 bits` = **8 bytes total!** — since `m < 2^20 = 1,048,576` for every bzip2 block of `n <= 900,000`!!) fits in **the SAME 445 KiB L2 footprint (or SMALLER!)** as today's `4B+2B` `edges` + `code` arrays — AND eliminates the `short_table` lookup for literal chains!!
    - We will test that exact `64-bit` packed `(target_20b | tag | len | inline_bytes_5B)` bound!
- **P5 (Closure decay of contracted map `Psi_{S'}`):**
  - Descents per row of `Psi_{S'}` increase sharply over `Psi_m`'s 0.797% (predicted >= 4%), confirming closure decay applies to chain-contracted `Psi_{S'}`.
