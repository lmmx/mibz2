# Schur-complement strip-only induction: exact conservation laws and irreducible `puts`

23 December 2026 · claim `permutation-product-discovery--schur-strip-complement` (mechanism `strip-complement-excursion-iet`) · parent `0164e72d0a7fc7e0924d649e4dd2917b80239f30`. Research only: no `src/` edit, no i9 queue entry, release untouched. Pre-registered predictions committed before data in [`research/permutation-product-probes/schur-strip-complement/PREDICTIONS.md`](../../research/permutation-product-probes/schur-strip-complement/PREDICTIONS.md) (`cf5f30ffb`).

## Verdict first

**Exact mathematical factorization with four proved-and-verified conservation laws; paid constructor STOP.**

De Morgan's law decomposes `[0, n)` purely from the thick `L`-run strips `T` and their `F`-images `LF(T)` — without inspecting a single retained thin row in `S`:

- `U = T ∩ LF(T)` (internal strip-to-strip transitions, width `|T| - m_nl`),
- `A = LF(T) \ T = S ∩ LF(T)` (non-literal entry doors in `S`, width `m_nl`),
- `T_out = T \ LF(T) = T ∩ LF(S)` (strip exit doors mapping via `Psi` to `B = S ∩ Psi(T)`, width `m_nl`),
- `S_lit = [0, n) \ (T ∪ LF(T)) = S ∩ LF(S)` (forward-literal rows, width `m - m_nl`).

Deleting `S_lit` from Open's auxiliary `WordIET` yields **Schur-T**, which computes the exact same non-literal map `A -> T_out -> B` and every return word byte-for-byte (verified: **895/895** tiny exhaustive checks, **1,071/1,071** random BWTs, **167/167** periodic BWTs, **2/2** explicit `self_close` fixed-point strip cases, **233/233** Wikidata Open blocks matching `block-costs.tsv` exactly, and **600/600** distinct Open-shaped blocks from `c00`/`c03`/`c07`).

**Why it STOPs as a decoder constructor:**
1. **`puts`, `put_bytes`, `put_over15`, `empty_one`, and every `put` branch count (`bot_wins`/`top_wins`/`equal`) are 100.00% invariant** between `Open` and `Schur-T` (**0/833** real-block violations, **0/1,238** synthetic violations).
2. **`Open.steps - SchurT.steps == Open.empty_both == Open.final_lit`** identically (**0/833** violations). All `1,920.1` removed steps on Wikidata (`2,284.9` on distinct) are zero-put `empty_both` literal forwards.
3. Even removing **every** excursion of length `1..=4` inside `T` (`Rem<=step4`: **39.92%** of `m_nl` on Wikidata, **53.16%** on distinct!) leaves **100.00% of `over15` puts untouched** (`1,688.1` and `1,666.4`), cuts `put_bytes` by only **0.47%** (Wikidata) / **1.51%** (distinct), and cuts `puts` by only **2.94%** / **6.93%** while increasing strip count by **+7.5%** / **+15.2%**.
4. In zero-alloc pinned-core timing (9 interleaved rounds, VM, `results/peel-price-*.txt`), the `O(s)` `T_dom \ T_img` set-difference sweep alone (`32.10 µs`/blk Wikidata, `43.87 µs`/blk distinct) plus the merge-based build delta (`+11.26` / `+40.90 µs`/blk) outweighs the `elim`-only win (`-26.73` / `-31.90 µs`/blk): **1.0745× slower** on Wikidata (`239.92` vs `223.28 µs`/blk) and **1.2041× slower** on distinct (`311.87` vs `259.01 µs`/blk).
5. Even granting `sweep` and `build` at **0 ns** and ignoring that `wiring` still breaks at every `T_out` (`B = Psi(T_out)`) skip, removing `empty_both` and `final_lit` saves at most ~20–29 ms ×4 CPU (~5–7 ms ×1 CPU), below the 3% gate (≥ 7.2 ms ×1 CPU) on current i9 prices.

## 1. Worked example

For `L = [a, n, n, b, $, a, a]` (`banana$`, `n = 7`, `strips = [(1, 5, 2, 'n'), (5, 2, 2, 'a')]`):
- `T = [1, 3) ∪ [5, 7)` (width 4), `LF(T) = [2, 4) ∪ [5, 7)` (width 4).
- `U = T ∩ LF(T) = [2, 3) ∪ [5, 7)` (width 3), `A = LF(T) \ T = [3, 4)` (width 1), `T_out = T \ LF(T) = [1, 2)` (width 1), `S_lit = [0, 1) ∪ [4, 5)` (width 2).
- `Open` runs on `[0, 7)` with `removed_sum = 7`, `m = 3`.
- `Schur-T` runs on `V = T ∪ LF(T)` with `removed_sum = |T| + m_nl = 5`, `m_nl = 1`, producing `3 -> 0` with word `(a, n, a, n)` (plus final `L[0] = a`).
- `S_lit = {0, 4}` bypasses induction completely: `0 -> Psi(0) = 4` (`$`), `4 -> Psi(4) = 3` (`b`).

On `b'{"id":"Q1","labels":{"en":{"value":"universe"}}}'` (`LIMIT = 1`): `Open` takes 15 steps (`empty_both = 6`, `empty_one = 8`, `puts = 1`, `final_nodes = 10`, `removed_sum = 48`); `Schur-T` takes 9 steps (`empty_both = 0`, `empty_one = 8`, `puts = 1`, `final_nodes = 4`, `removed_sum = 21`).

## 2. Exact conservation laws (Theorems A–D)

Let `S ⊔ T = [0, n)` with `T` a union of `s` disjoint `L`-runs (strips `t_j` with `F`-images `I_j = LF(t_j)`), `V = T ∪ LF(T) = U ⊔ A ⊔ T_out`, and `S_lit = [0, n) \ V`.

- **Theorem A (`empty_both` exact accounting):**
  `Open.steps - SchurT.steps = Open.empty_both = Open.final_lit`.
  *Proof:* Deleting `S_lit` removes the exact rows where both `order[0]` (`S`) and `order[1]` (`LF(S)`) hold untouched empty-word terminal gaps (`A ∩ T_out = ∅`). Since `insert_after` preserves coordinate alignment of all unvisited rows in `order[0]` and `order[1]`, every row of `S_lit` meets its twin empty-word gap directly in a single `empty_both` step, contributing one final empty-word node (`final_lit`) and zero word concatenations. Every remaining step acts exclusively on `V` in exact lockstep with `Schur-T`. (Holds even with `self_close > 0`, checked on explicit fixed-point strips `L = [0, 0, 1, 1]`.)
- **Theorem B (exact `puts` and `empty_one` invariance):**
  `SchurT` preserves `Open`'s exact `puts`, `put_bytes`, `put_over15`, `put_long_gt8`, `empty_one`, `self_close`, and the per-branch `put` counts (`bw_cls[2]`, `tw_cls[2]`, `eq_cls[2]`).
  *Proof:* Immediate from the lockstep projection of `Open` onto `V`: every removed `S_lit` step has `wx = wy = []`, so it never creates a `put`, never performs an `empty_one` move, and never changes the word length or partner identity of any node in `V`.
- **Theorem C (zero `empty_both` in `Schur-T`):**
  `SchurT.empty_both = 0`.
  *Proof:* Initially, every `word = []` node in `order[0]` covers a subset of `A = LF(T) \ T`, and every `word = []` node in `order[1]` covers a subset of `T_out = T \ LF(T)`. Since `A ∩ T_out = ∅` and unvisited rows stay coordinate-aligned, no empty-word node in `order[0]` can meet an empty-word node in `order[1]`. Whenever an empty-word node is moved onto the opposite list, it pairs with a non-empty node and immediately acquires a non-empty word (`|wd| ≥ 1`). Thus no empty-word node ever re-enters the active region from the left either, and termination (`left = |T| + m_nl`) stops before any untouched terminal is popped.
- **Theorem D (`Peel1` exact `puts` invariance):**
  Removing `T_in ∩ T_out = {t ∈ T : LF(t) ∈ A ∧ t ∈ T_out}` (all 1-step excursions, 2-byte return words) from `T` strictly preserves `puts` and `put_bytes` (0/833 real-block violations, 0/1,071 random-BWT violations).
  *Reason:* Each `t ∈ T_in ∩ T_out` already splits its strip against `T_out` (on `order[1]`) and its `LF(t) ∈ A` splits `LF(s)` against `A` (on `order[0]`), both via `empty_one` steps with zero `puts`. Removing `t` deletes those two `empty_one` steps while leaving the exact `U`-side strip partition and every non-empty `put` unchanged.

*Proposed Lean 4 statements (not compiled — no Lean toolchain in this VM):*

```lean
-- Over `LeanBwt.Cost` / `WordIET` (sketch only, uncompiled):
theorem schur_empty_both_zero (L : Fin n → α) (T : List Strip) :
    (schurRun L T).cost.emptyBoth = 0

theorem open_eq_schur_plus_empty_both (L : Fin n → α) (T : List Strip) :
    (openRun L T).cost.steps = (schurRun L T).cost.steps + (openRun L T).cost.emptyBoth ∧
    (openRun L T).cost.puts = (schurRun L T).cost.puts ∧
    (openRun L T).cost.putBytes = (schurRun L T).cost.putBytes ∧
    (openRun L T).cost.emptyOne = (schurRun L T).cost.emptyOne
```

## 3. Exact census: 233 Wikidata Open blocks & 600 distinct Open-shaped blocks

Corpora from `origin/bench-data` (`21f17ee6f953542e4b5af5fb3642739f47c90245`): all 233 Open blocks of `windows/wikidata-20261019/w00..w11.bin` (`block-costs.tsv` exact match: `steps = 2,668,970`, `puts = 1,647,746`, `self/bw/tw/eq = 0 / 632,144 / 1,049,954 / 986,872`) and the first 600 Open-shaped (`n/m ≥ 4`, `LIMIT = 16`) distinct blocks from `prefix/wikidata-20261214/` (`c00.bin`, `c03.bin`, `c07.bin`; `deep_probe` stops at 600 blocks total).

### 3.1 `Open` vs `Schur-T` (per-block means)

| Metric | Wikidata Open | Wikidata Schur-T | S/O | Distinct Open | Distinct Schur-T | S/O |
|---|---:|---:|---:|---:|---:|---:|
| `n` | 899,990.0 | — | — | 899,948.8 | — | — |
| `m` | 114,024.0 (12.67%) | — | — | 202,261.5 (22.47%) | — | — |
| `m_nl` (`\|A\| = \|T_out\|`) | 21,007.2 (18.42% of `m`) | — | — | 47,141.3 (23.31% of `m`) | — | — |
| `strips` | 3,240.4 | 3,240.4 | 1.000 | 3,316.1 | 3,316.1 | 1.000 |
| `init_nodes` | 7,738.1 | 5,204.4 | **0.6726** | 8,739.2 | 6,620.7 | **0.7576** |
| `dom_terms` (`S` vs `A`) | 2,337.4 | 806.4 | **0.3450** | 2,889.2 | 1,275.6 | **0.4415** |
| `img_terms` (`LF(S)` vs `T_out`) | 2,160.3 | 1,157.6 | **0.5358** | 2,543.6 | 2,018.5 | **0.7935** |
| `removed_sum` | 899,990.0 | 806,973.2 | **0.8966** | 899,948.8 | 744,828.7 | **0.8276** |
| `steps` | 11,454.8 | 9,534.7 | **0.8324** | 14,926.5 | 12,641.6 | **0.8469** |
| `empty_both` | 1,920.1 | **0.0** | **0.0000** | 2,284.9 | **0.0** | **0.0000** |
| `empty_one` | 2,462.8 | 2,462.8 | **1.0000** | 4,429.8 | 4,429.8 | **1.0000** |
| `puts` | 7,071.9 | 7,071.9 | **1.0000** | 8,211.8 | 8,211.8 | **1.0000** |
| `put_bytes` | 141,237.0 | 141,237.0 | **1.0000** | 115,992.4 | 115,992.4 | **1.0000** |
| `put_over15` | 1,688.1 | 1,688.1 | **1.0000** | 1,666.4 | 1,666.4 | **1.0000** |
| `final_nodes` | 3,502.6 | 1,582.5 | **0.4518** | 5,334.7 | 3,049.8 | **0.5717** |

*(Per-block `deep_probe` distinct means reflect exact `n/m ≥ 4` sampling across the three chunks; full raw logs in `results/`.)*

### 3.2 `Rem<=step1..4` (removing all excursions of length `1..=k` before `Schur-T`)

| Arm | Strips | `init` | `steps` | `empty1` | `puts` | `put_bytes` | `over15` | `final_nl` | `% m_nl` removed |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Wikidata 233** Open | 3,240.4 | 7,738.1 | 11,454.8 | 2,462.8 | 7,071.9 | 141,237.0 | 1,688.1 | 1,582.5 | 0.00% |
| Wikidata `Schur-T` | 3,240.4 | 5,204.4 | 9,534.7 | 2,462.8 | 7,071.9 | 141,237.0 | 1,688.1 | 1,582.5 | 0.00% |
| Wikidata `Rem<=step1` (2B) | 3,259.6 | 4,688.1 | 8,874.9 | 1,803.0 | 7,071.9 | 141,237.0 | 1,688.1 | 1,222.2 | 17.59% |
| Wikidata `Rem<=step2` (≤3B) | 3,367.8 | 4,596.7 | 8,547.0 | 1,516.5 | 7,030.5 | 141,154.3 | 1,688.1 | 1,039.1 | 28.31% |
| Wikidata `Rem<=step3` (≤4B) | 3,441.0 | 4,561.0 | 8,348.8 | 1,387.9 | 6,960.8 | 140,937.9 | 1,688.1 | 941.8 | 34.18% |
| Wikidata `Rem<=step4` (≤5B) | 3,482.1 | 4,494.9 | 8,120.6 | 1,256.6 | 6,864.0 | 140,575.5 | **1,688.1** | 850.9 | **39.92%** |
| **Distinct 600** Open | 3,316.1 | 8,739.2 | 14,926.5 | 4,429.8 | 8,211.8 | 115,992.4 | 1,666.4 | 3,049.8 | 0.00% |
| Distinct `Schur-T` | 3,316.1 | 6,620.7 | 12,641.6 | 4,429.8 | 8,211.8 | 115,992.4 | 1,666.4 | 3,049.8 | 0.00% |
| Distinct `Rem<=step1` (2B) | 3,443.4 | 6,048.6 | 11,520.6 | 3,308.8 | 8,211.8 | 115,992.4 | 1,666.4 | 2,402.5 | 22.52% |
| Distinct `Rem<=step2` (≤3B) | 3,607.9 | 5,771.0 | 10,706.8 | 2,671.3 | 8,035.6 | 115,639.8 | 1,666.4 | 1,953.8 | 36.56% |
| Distinct `Rem<=step3` (≤4B) | 3,735.2 | 5,651.0 | 10,264.2 | 2,370.5 | 7,893.7 | 115,194.0 | 1,666.4 | 1,706.5 | 43.70% |
| Distinct `Rem<=step4` (≤5B) | 3,820.8 | 5,468.0 | 9,668.9 | 2,026.4 | 7,642.5 | 114,237.4 | **1,666.4** | 1,435.7 | **53.16%** |

**What survives on distinct Wikidata blocks:**
- On distinct blocks, `m_nl` is **2.24× larger** (`47.1k` vs `21.0k`), `empty_one` jumps **+80%** (`4,430` vs `2,463`, **29.7% of all Open steps!**), and `puts` is **+16.1%** (`8,212` vs `7,072`), yet **`put_bytes` is 17.9% smaller** (`116.0 KB` vs `141.2 KB`) and **`over15` is virtually identical** (`1,666` vs `1,688`)!
- Non-literal excursions on distinct blocks are heavily short-tailed: **53.16%** have length `≤ 4` (2–5 bytes total) vs **39.92%** on benchmark Wikidata, and **LONG** (≥17 B) falls from **34.90%** of `m_nl` to **21.73%**.
- Yet **100.00% of `over15` puts** live in excursions of length `≥ 5` (`≥ 6` bytes total) on both corpora.

### 3.3 Why `S_lit` runs in `[0, m)` (`360` / `433.5`) do NOT yield `433.5` literal wiring bands

In retained coordinates `[0, m)` (where strips `T` have width 0), `S_lit` forms only **360.1** runs/blk (**433.5** after `F`-bucket splits) on Wikidata (`538.0` / `626.0` on distinct), versus Open's **1,920.1** `final_lit` nodes (`2,284.9` on distinct) — a **4.43×** (Wikidata) / **3.65×** (distinct) drop. However, in `wiring`, two adjacent `S_lit` rows `x < x'` separated in `[0, n)` by a `T_out` row `t ∈ T ∩ LF(S)` have `Psi(x) < Psi(t) < Psi(x')` with `Psi(t) ∈ B ⊆ S`, which creates a queue-rank skip in `L`-order! Those `T_out` cuts are precisely the **0.6%** forward-literal skips (~554/blk) found in `psi-closure-decay`, reconciling `433.5 + ~554 ≈ 987` against `D2`'s `1,051.5` maximal literal bands.

## 4. Paid constructor timing (VM, pinned core, zero-alloc, 9 interleaved rounds)

| Corpus | `sweep_contig` alone | `Open` build+elim | `Schur-T` sweep+build+elim | `Schur-T / Open` total | `Schur-T / Open` elim-only |
|---|---:|---:|---:|---:|---:|
| Wikidata 233 Open | 32.10 µs | 223.28 µs (86.62 + 136.66) | 239.92 µs (129.98 + 109.93) | **1.0745×** | **0.8044×** (−13.9 ns/empty_both) |
| Distinct 600 | 43.87 µs | 259.01 µs (81.58 + 177.42) | 311.87 µs (166.35 + 145.52) | **1.2041×** | **0.8202×** (−14.0 ns/empty_both) |

(With `img_idx` indirect gather inside the sweep in `results/deep-probe-*.txt`, `sweep` was `81.97 µs` Wikidata / `92.57 µs` distinct, pushing total ratio to `1.2604×` / `1.3220×`.)

**Implication for future work:** Open's `x < s.from` / `x < s.to` gap construction is strictly cheaper than computing `T_dom \ T_img` explicitly (even in `O(s)` contiguous memory), because `empty_both` steps cost less than the set-difference sweep plus merge-build overhead. Any substantial algorithmic reduction in Open induction must attack the **long-excursion `puts` core** (the ~`1,680` `over15` puts and ~`6,860`–`7,640` `k ≥ 5` puts), or — on **distinct** blocks specifically — the **`empty_one` (29.7% of all steps!)** zero-put moves, without adding a separate `O(s)` interval-diff pass.

## 5. Predictions scorecard

| # | Prediction | Outcome |
|---|---|---|
| P1 | Exactness on tiny, 233 Wikidata, and distinct | **Held:** 895/895 tiny + 1,071/1,071 random + 167/167 periodic + 2/2 `self_close` + 233/233 Wikidata (`block-costs.tsv` exact) + 600/600 distinct, 0 failures. |
| P2 | `removed_sum` 14–16% smaller (Wikidata), 26–30% (distinct) | **Missed (formula bug corrected):** `removed_sum` is `\|T\| + m_nl = n - (m - m_nl)`, not `\|U\|`: **10.34%** smaller (Wikidata) and **17.24%** smaller (distinct). |
| P3 | `\|A_iv\| + \|T_out_iv\|` within 0.6×–1.5× of Open's gaps | **Better than predicted:** **0.437×** (1,964 vs 4,498) on Wikidata; **0.606×** (3,294 vs 5,433) on distinct. |
| P4 | `steps` −10%+ (Wikidata), −15%+ (distinct); `puts` invariant | **Held:** `steps` −16.76% / −15.31% (exactly `empty_both = final_lit`); `puts`, `put_bytes`, `over15`, `empty_one` 100.00% invariant. |
| P5 | Advance iff net saving ≥ 3% (≥ 7.2 ms ×1 CPU) | **STOP as pre-registered:** `puts` invariant, `sweep + build` > `elim` win (1.075× / 1.204×), and even free-sweep ceiling < 3%. |

## 6. Reproduce

```bash
python3 research/permutation-product-probes/schur-strip-complement/verify_tiny.py
cargo build --release --manifest-path research/permutation-product-probes/schur-strip-complement/harness/Cargo.toml
# Extract w00..w11.bin and c00/c03/c07.bin from origin/bench-data (21f17ee6f953542e4b5af5fb3642739f47c90245)
taskset -c 1 .../target/release/deep_probe wikidata-233-open wikidata-win research/cost-map/results/block-costs.tsv "$SCRATCH"/win/w*.bin
taskset -c 1 .../target/release/peel_and_price wikidata-233-open wikidata-win research/cost-map/results/block-costs.tsv "$SCRATCH"/win/w*.bin
```
