# Mathematical and Algorithmic Basis of Separator-Parse Inverse BWT (SPI)

**Investigation:** `permutation-product-discovery--spi-math-basis` (branch `ag/spi-math-basis`)  
**Read-only inputs drawn on:** `af4605347cef16c0dc389a9b139749134290dddd:research/uc-intermediate/` (W0 `e4b03351`/`b95d013c`, W1 `43970de3`, W2 interim `af460534` — **zero modifications** to `claude/focused-mayer-sr9l03`).  
**Scope:** Independent mathematical formalization, lower bounds, alternative factorizations (distinct from W2's `K-ii`/`K-iii` bucket-grouped and `merge3`+`dfs2` run-graph constructors), generic/adversarial semantics, Lean 4 verification, 233+119 real Open-block census verification, and proof-and-price synthesis against the frozen **9.80 ms x1 net bar**.

---

## 0. Executive Verdict

**VERDICT: INDEPENDENT REFUTATION & STRUCTURAL CLOSURE (no viable native body warranted).**

SPI's consumer ceiling is real (W1 unchecked **+61.4 ms x1** after 34.2 ms fixed terms, free constructor; W2 checked **+52.62 ms x1** [41.10, 74.14] after fixed terms, or **79.78 ms x1** free-constructor checked net from `110.42 - 1.3 × 23.57`), leaving an all-in constructor budget of **53.83 ms x1** (checked 1.3× margin) or **77.05 ms x1** (1.0× raw) to clear the frozen **9.80 ms x1** net bar.

No tested structural reduction bypasses the constructor floor:

1. **Working-set impossibility (100% of real Open blocks):** Even storing ONE bare target run-id `k' ∈ [0, r)` per run (`r · ⌈log₂ r⌉ / 8` bytes — no lengths, no bytes, no deltas, no multi-edges, no trie, no dictionary) exceeds **32 KiB L1d on 233/233 x1 blocks (2.93×–12.36×, mean 4.07×)** and **119/119 distinct blocks (3.99×–9.78×, mean 7.70×)**. With optimal per-bucket Rice gap coding (6.0–9.5 bits/run), the bare target stream still exceeds L1d by **1.5×–2.8×** before rank/select indices, lengths, bytes, or multi-edges.
2. **Event lower bound (100% of real Open blocks & all 5 separator classes):** Partition refinement proves `cells_bwd ≥ max(r_reach, N_suffix)` and `cells_fwd ≥ max(r_reach, |P_strict(D)|)` (exact equality on absent-separator blocks). Across 233 x1 blocks for `','`, `fwd_events = 1.838 r` (train, 28.58 M x1) / `1.947 r` (held), `trie_nodes = 1.235 r` (19.21 M x1), and `cells_bwd = 3.500 r`.
3. **Hard `o(r)` impossibility:** An explicit valid single-cycle family with constant `(V, D, |P|) = (2, 2, 2)` and `r` runs flips its decoded words under one interior adjacent swap — no algorithm can recover exact SPI in `o(r)` time on arbitrary BWT inputs even without materializing the dictionary.
4. **Memory-floor arithmetic kills even a zero-instruction `L2` walk:** On x1 (`28.58 M` forward events), even a hypothetical 12-lane MLP-saturated gather into a bare L2-resident table (`MODEL s2` 10T L2 gather = `1.33 ns/hop`) costs **38.01 ms x1** for loads alone — which plus the 22-Ir merge floor (**17.51 ms**) equals **55.52 ms x1 > 53.83 ms checked budget** (**-1.69 ms x1 left for ALL compute, branching, cell cuts, trie pushes, dictionary copies, guards, and front emission**). On **distinct** blocks (`r = 117,747`), `4 B/run = 460 KiB` spills L2 into L3 (`4.45 ns/hop`).
5. **Four new alternative factorizations independently refuted:**
   - **Dual `Y_c = {i : F[i] = c} ∪ {ψ p}`:** Cuts `fwd_events` by 10–17% (shared leading separator byte), **but breaks word-local RLE1 when `count = 44 = ','`** (proved in Lean 4: `dual_rle1_count_eq_sep_counterexample`) and remains 6×–10× over budget.
   - **Multi-step `Ψ^k` contraction (`k = 2, 3, 4`):** Exact identity discovered: **`|pieces(Ψ²)| = |edges(G_bip(L))|`** (exact to 3 decimals across all 5 tested corpora). Composing `Ψ^k` **multiplies** intervals (`1.00 → 1.45 → 1.87 → 2.27 × r` on JSON-like text), crossing `fwd_events = 1.838 r` by `k = 3`.
   - **Multi-separator tower peeling (`X_{',:'} → X_{','}`):** Proven dominated by **1.250×** direct events on 117 real x1 train blocks (`17.54 M` vs `14.03 M` events, lower bound before lookup/copy costs).
   - **Skipping dictionary materialization (`o(Λ)` sufficient stats):** Warm-cache `Λ`-byte sequential copy measured at **0.0399 ns/B (25.08 GB/s)** (`~1.5 ms x1` warm). Dictionary copying is NOT the binding floor; the `r`-indexed random-access walk is.

---

## 1. Lean 4 Machine-Checked Foundation (`lean/SpiMathBasis.lean`)

Self-contained **Lean 4.37.1** (`Init`/`Std` only — zero external dependencies, **zero `sorry`**, **zero custom axioms**; full output in [`out/lean_verify.txt`](out/lean_verify.txt)).

```sh
lean research/permutation-product-probes/spi-math-basis/lean/SpiMathBasis.lean
```

| theorem / counterexample | what it proves | axioms |
|---|---|---|
| `spiReadout_eq_psiWalk` | For ANY `FinPerm n` (single- or multi-cycle), ANY alphabet `α`, and ANY `inS` containing `p` (incl. absent sep `{p}` and all-sep `Fin n`), `spiReadout` equals raw `ψ`-walk | standard only |
| `tower_one`, `tower_two` | Nested separator tower law: for `T ⊆ S`, `firstReturn π T` composes `firstReturn π S` with additive return times and concatenated forward return words | standard only |
| `lf_strict_mono_on_sep` | On single-byte `X_c = {i : L[i] = c}`, `LF` is strictly order-preserving (`Q' = id` onto contiguous `F`-bucket `F_c`) | `propext` only |
| `primal_dual_sep_equiv` | Exact bijection between primal `X_c` and dual `Y_c = {y : F[y] = c}` via `LF` (1-byte cyclic shift) | **none** |
| `dual_bucket_is_interval` | `F_c = LF(X_c)` is order-convex (single contiguous interval in `Fin n`) | `propext` only |
| `hidden_cycle_counterexample` | Explicit 2-cycle `(0 1)(2 3)` with `X = {0}`: `Psi_X` is a 1-cycle covering `X`, yet `∑ τ = 2 ≠ 4` catches the hidden cycle (`rawlen` sum is **necessary**) | standard only |
| `unrle_append_after_quartet` | General word-local RLE1 soundness after a reset-ending `(c,c,c,c,extra)` token (matching `src/rle.rs::unrle_scalar`, incl. `none` on truncated trailing quartet) | standard only |
| `primal_rle1_count_eq_sep_exact` | On `T = "xxxx,a"` (`count = 44 = ','`), primal `X_c` splits `["xxxx,", "a"]` and word-local `unrle` equals `unrle T` (`48 × 'x' ++ "a"`) | standard only |
| `dual_rle1_count_eq_sep_counterexample` | On the SAME `T = "xxxx,a"`, dual `Y_c` splits `["xxxx", ",a"]` and word-local `unrle` returns `none` (truncated quartet!) — **proves primal/dual RLE1 asymmetry** | standard only |
| `primal_rle1_four_sep_counterexample` | On `T = ",,,,\x00"`, primal `X_c` word-local `unrle` emits literal `\x00` (5 bytes vs 4) — **proves guard `G1*` is necessary** | standard only |
| `distinctPairs_ge_max` | Finite partition-refinement bound: `|{(P₁ x, P₂ x)}| ≥ max(|P₁|, |P₂|)` — instantiates `cells_bwd ≥ max(r_reach, N_suffix)` and `cells_fwd ≥ max(r_reach, |P_strict|)` | standard only |
| `adv_words_same_len_diff_bytes` | Explicit family `advWordA k` vs `advWordB k` (length `2k+3`) differing by one interior swap | standard only |
| `ex6_*`, `exMulti6_*`, `exOne_*` | Executable `decide` tests: single-cycle `','`, absent sep, all-sep, multi-cycle refusal + exact readout, and `n = 1` | standard only |

**Note on the `count = 44 = ','` nuance:** `spi-consumer.md` §3.1 is **sound** for primal `X_c` (even when `count = ','` is immediately followed by 3 commas: machine-checked in `primal_rle1_count_then_three_commas`, where `G1*` refuses conservatively without ever producing wrong bytes), and **unsound** for dual `Y_c`.

---

## 2. Exact Census Bounds on 233 x1 + 119 Distinct Real Open Blocks

Generated read-only from `af460534:research/uc-intermediate/` via [`scripts/census_bounds.py`](scripts/census_bounds.py); full output in [`out/census_bounds.md`](out/census_bounds.md) and [`out/census_bounds.json`](out/census_bounds.json).

### 2.1 Information-Theoretic Working-Set Floor (Bare Target Run-ID Array Only)

`W_target = r · ⌈log₂ r⌉ / 8` bytes — stores ONE target run-id `k' ∈ [0, r)` per run and **nothing else**:

| split | blocks | mean `r` | min–max `r` | `W_target` mean / max | `W_target / L1d` (32 KiB) | `> L1d` | `> L2` (256 KiB) | `4 B/run > L2` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| x1 all | 233 | 64,985 | 47,936–179,972 | 130.2 / 395.4 KiB | **4.07×** (2.93×–12.36×) | **233/233** | 8/233 | 57/233 |
| distinct all | 119 | 117,747 | 65,395–142,424 | 246.5 / 312.9 KiB | **7.70×** (3.99×–9.78×) | **119/119** | 41/119 | **118/119** |

### 2.2 Partition-Refinement Lower Bounds Verified Per Block

- `cells_bwd ≥ max(r, nfrag)`: **100%** across all 233 x1 blocks × 5 classes (1,165/1,165), 12 distinct dev × 2 classes, and 59 distinct held × 2 classes.
- `fwd_events ≥ max(r, trie_nodes)`: **100%** across all 233 x1 blocks × 3 classes (`','`, `':'`, `',:'`: 699/699).
- Multi-separator tower peeling (`X_{',:'} → X_{','}`, x1 train): `12,448,099` (`X_{',:'}` fwd) + `5,092,866` (`':'` rows eliminated) = **`17,540,965`** vs **`14,031,173`** direct (**1.250×** worse, lower bound).

### 2.3 Break-Even Constructor Budgets vs Frozen 9.80 ms x1 Net Bar (`','`, x1 scale)

| budget scenario | ms x1 | / run (15.55 M) | / fwd event (28.58 M) | / trie node (19.21 M) | / `Lam` byte (37.35 M) | / piece (1.55 M) | / word (0.86 M) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Checked 1.3× all-in | **53.83** | 3.46 ns | **1.88 ns** | 2.80 ns | 1.44 ns | 34.66 ns | 62.41 ns |
| Raw 1.0× all-in | **77.05** | 4.96 ns | **2.70 ns** | 4.01 ns | 2.06 ns | 49.61 ns | 89.33 ns |
| Checked after 22-Ir merge (17.51 ms) | **36.32** | 2.34 ns | **1.27 ns** | 1.89 ns | 0.97 ns | 23.39 ns | 42.11 ns |
| Checked after W1 fixed (34.2 ms) | **19.63** | 1.26 ns | **0.69 ns** | 1.02 ns | 0.53 ns | 12.64 ns | 22.76 ns |

---

## 3. Independent Alternative Factorization & Generic Suite (`probe/src/main.rs`)

Safe Rust (`#![forbid(unsafe_code)]`), isolated crate. Full output in [`out/probe_results.txt`](out/probe_results.txt).

```sh
RUSTUP_AUTO_INSTALL=0 cargo run --release --manifest-path research/permutation-product-probes/spi-math-basis/probe/Cargo.toml
```

### 3.1 Generic Exactness, Primal `X_c` vs Dual `Y_c`, and Adversarial Cases

| case | `n` | `r` | `X_c` `V` / `D` / `P` | `X_c` `fwd_ev` / `bwd_c` | `Y_c` `fwd_ev` / `bwd_c` | `Lam` | exact | guard |
|---|---:|---:|---:|---:|---:|---:|---|---|
| `induction-prose.txt` (real, sep `' '`) | 12,745 | 6,695 | 2,180 / 1,009 / 1,935 | 8,199 / 8,683 | 7,987 / 8,872 | 7,864 | YES | ok / - |
| `src/open.rs` 32K (real, sep `','`) | 32,768 | 10,437 | 677 / 455 / 543 | 28,203 / 27,439 | 28,064 / 27,567 | 30,036 | YES | ok / - |
| Wikidata-like JSON 32K (sep `','`) | 32,768 | 2,967 | 1,379 / 571 / 986 | 5,469 / 10,169 | 4,906 / 10,523 | 10,828 | YES | ok / - |
| Random binary 16K (sep `','`) | 16,384 | 16,251 | 74 / 73 / 74 | 16,384 / 16,383 | 16,383 / 16,384 | 16,383 | YES | ok / - |
| Comma-dense adv 16K | 16,384 | 7,503 | 5,121 / 11 / 4,593 | 9,957 / 7,509 | 8,275 / 7,515 | 33 | YES | ok / - |
| Absent sep 8K (`abcde...`) | 8,192 | 6 | 1 / 1 / 1 | 8,192 / 8,192 | 8,192 / 8,192 | 8,192 | YES | ok / - |
| All sep 4K (`,,,...`) | 4,096 | 1 | 4,096 / 1 / 1 | 1 / 1 | 1 / 1 | 1 | YES | refuse / G1* |
| Single byte (`n = 1`) | 1 | 1 | 1 / 1 / 1 | 1 / 1 | 1 / 1 | 1 | YES | ok / G1* |

**Edge & malformed checks (all passed):** periodic `"abc," × 100` (exact readout, `spi_single = false`, `full_single = false`); corrupt 1-byte L (exact readout, `spi_single = false`); `p ≥ n` refused cleanly; RLE1 `count = ','` (`"xxxx,a"`): primal exact, dual fails with truncated quartet; RLE1 `",,,,\x00"`: primal differs from full `unrle` (`G1*` catches); `o(r)` adversary `(V, D, P) = (2, 2, 2)` at `k = 16, 64` has `r = 6 vs 8` and `L ≠ L'`.

**Note on the strict-prefix refinement:** An earlier assertion checking `cells_fwd ≥ trie_nodes` caught an exact off-by-one on `absent sep 8K` (`V = 1`, `Lam = 8,192`, `cells_fwd = 8,192`, `trie_nodes = 8,193` because the full-word terminal leaf enters `X` before issuing an outgoing transition). The exception-free theorem uses proper prefixes `|P_strict(D)|`: `8,192 = 8,192` (tight equality!).

### 3.2 Monotone F-Bucket Succinct `Psi` Entropy & Exact `Ψ^k` Piece Counts

| case | `r` | `edges/r` | `Ψ²/r` | `Ψ³/r` | `Ψ⁴/r` | raw b/r | γ b/r | opt Rice b/r | varint b/r |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `induction-prose.txt` | 6,695 | **1.339** | **1.339** | 1.530 | 1.654 | 13.00 | 7.25 | 6.80 | 8.72 |
| `src/open.rs` 32K | 10,437 | **1.413** | **1.413** | 1.688 | 1.898 | 14.00 | 7.03 | 6.79 | 8.72 |
| Wikidata-like JSON 32K | 2,967 | **1.453** | **1.453** | 1.870 | **2.273** | 12.00 | 6.24 | **5.99** | 8.23 |
| Random binary 16K | 16,251 | **1.008** | **1.008** | 1.008 | 1.008 | 14.00 | 14.19 | 9.47 | 12.82 |
| Comma-dense adv 16K | 7,503 | **1.587** | **1.587** | 1.882 | 2.035 | 13.00 | 3.36 | 2.59 | 8.00 |

- **New exact identity verified:** `|edges(G_bip(L))| = |pieces(Ψ²)|` (identical to 3 decimal places on every corpus!).
- **Succinctness does NOT rescue L1d:** At `5.99 bits/run` (optimal per-bucket Rice, JSON-like), `r = 65K` takes `48.7 KiB` (**1.52× L1d**) and `r = 118K` takes `88.3 KiB` (**2.76× L1d**) — before rank/select directories, run lengths, bytes, or multi-edges.

### 3.3 E2 VM Primitive Micro-Benchmarks (1 thread, aligned `Vec<u16>`/`Vec<u32>`, med-3 — **NOT i9 E3**)

| array geometry | `seq ns/r` | `1-lane ns/hop` | `12-lane ns/hop` | tier |
|---|---:|---:|---:|---|
| 32 KiB L1d control (`8K × 4B u32`) | 0.536 | 1.947 | 0.528 | L1d |
| **128 KiB `~W_target` x1 (`65K × 2B u16`)** | **0.332** | **4.587** | **0.508** | **L2** |
| 256 KiB x1 mean (`65K × 4B u32`) | 0.557 | 5.040 | 0.627 | L2 |
| 460 KiB dist mean (`118K × 4B u32`) | 0.554 | 6.886 | 0.766 | L2/L3 |
| 703 KiB x1 max (`180K × 4B u32`) | 0.556 | 8.588 | 1.034 | L3 |
| 512 KiB x1 mean (`65K × 8B`) | 0.557 | 7.018 | 0.746 | L2/L3 |
| 1024 KiB `~rec+edges` (`65K × 16B`) | 0.656 | 12.787 | 1.220 | L3 |

**Sequential `Lambda`-byte copy (153 KiB, warm cache): `0.0399 ns/B` (25.08 GB/s).**

---

## 4. Final Ranking & Proof-and-Price Synthesis (vs Frozen 9.80 ms x1 Net Bar)

Prices use W2's checked consumer (`23.57 ms x1`, removed `110.42 ms x1`, checked budget `53.83 ms x1` at 1.3× margin). Note W1's unchecked `+61.4 ms x1` ceiling is a free-constructor ceiling after 34.2 ms fixed terms, NOT end-to-end performance.

| rank | mechanism / factorization | constructor bound or measured (x1 ms) | net vs Open (1.3× checked) | verdict | binding reason |
|---:|---|---:|---:|---|---|
| 1 | `X_c` consumer alone (free constructor — **not buildable**) | 0.00 (unphysical) | +79.78 (+52.62 after W1 fixed) | ceiling only | assumes free exact `Psi_X` + dictionary |
| 2 | Dual `Y_c` (`F`-side separator, 10–17% fewer fwd events) | ≥ 1.6×–1.8× `r` × 1.33 ns L2 + merge (≥ 50 ms memory alone; realistic > 320 ms) | **< -300 ms** (unsound RLE1) | **STOP** | breaks word-local RLE1 on `count = 44 = ','`; still hits `r`-table floor |
| 3 | Monotone-bucket succinct `Psi` (`Rice`, 6.0 b/r) | ≥ 48.7 KiB (1.5× L1d) + decode/rank/select > 20 Ir/ev | **< -100 ms** | **STOP** | fails L1d residency even at entropy lower bound |
| 4 | Multi-separator tower peeling `X_{',:'} → X_{','}` | ≥ `1.250×` direct events (`17.54 M` vs `14.03 M` train) | **< -400 ms** | **STOP** | strictly dominates direct `X_{','}` event count |
| 5 | Multi-step `Ψ^k` (`k = 2..4`) contraction | `1.00 → 1.45 → 1.87 → 2.27 × r` pieces | **< -400 ms** | **STOP** | multiplies pieces instead of contracting |
| 6 | Permutation-only `Psi_X` (skip `Λ` copy) | saves only `~1.5 ms` warm `Λ` copy; leaves `r`-indexed walk intact | **< -280 ms** | **STOP** | `Λ` copy (0.04 ns/B warm) is not the bottleneck |
| 7 | W2 `merge3`+`dfs2` (referenced, not duplicated) | 386.54 ms (guard: 393.16 ms) | **-422.72** (guard: -431.33) | STOP (W2) | 11.07 ns/event × 28.58 M + 63.80 ms merge |
| 8 | W2 `K-iii` bucket/sorted cells (referenced, not duplicated) | 552.8 ms | **-638.8** | STOP (W2) | 12.66 ns/cell + 12.27 ns/run pre |

### Exact Generic Semantics & Fallback Contract (No Corpus-Specific Dispatch)

Any future data-shaped SPI variant MUST dispatch purely on structural predicates (zero JSON/Wikidata assumptions):
1. Reject `n == 0` or `p ≥ n` (admission).
2. Bound arena/frame/depth (`MAXD`, `CAP`, `FCAP`) with per-append guards (not per-frame — W2 §6.2 defect).
3. Verify `G1*` (no 3 consecutive separator-only visits; conservative safe refusal for primal `X_c` only — **never** use dual `Y_c` with word-local RLE1 unless `count == sep` is also guarded).
4. Verify `spiCoverGuard`: single-cycle `Psi_X` (`taken == V`) **AND** `∑ w · rawlen == n` (Lean: `hidden_cycle_counterexample`).
5. On ANY refusal (absent separator, `V < 256`, `G1*`, non-single-cycle, over-cap), fall back cleanly to Open's route and charge wasted constructor time.

### Last Reopen Condition

SPI construction only reopens if a **branch-free, non-walk, MLP-saturated (≥ 12-lane)** exact algorithm computes `Psi_X` + dictionary without a per-event random gather into an `r`-sized table **OR** reduces `merge3` + walk + dictionary + guards below **1.88 ns/event** (53.83 ms x1 checked, including `≤ 1.79 ns/Open-visit` on distinct blocks where `r = 118K` spills L2). No known exact operation satisfies this for arbitrary BWT columns (and `o(r)` is impossible in general).
