# Mathematical & Algorithmic Foundations of Separator-Parse Inverse BWT (SPI)

**Verdict: Closed (refutation + proof-and-price synthesis; no native prototype warranted).**
Every exact SPI constructor from `(runs, p)` faces verified information-theoretic, partition-refinement,
and E1 Cachegrind primitive floors that exhaust the checked `53.83 ms x1` constructor budget
(and the `77.05 ms x1` 1.0x budget) before word/piece assembly. No HELD block (`x1 >= 117`,
`distinct % 50 == 25`) was read.

## Scope & Provenance

- **Inputs read (read-only; live campaign `claude/focused-mayer-sr9l03` unmodified):**
  - W0/W1 checkpoints `b95d013c` and `43970de3` (`waves/W1/interval-maps.md`, `waves/W1/RANKING.md`, `model/MODEL.md`, `model/CLOSURES.md`).
  - W2 interim `af460534` (`waves/W2/spi-consumer.md`, `waves/W2/spi-cell-kernel.md`, `waves/W2/spi-forest-kernel.md`, `waves/W2/retained-set-frontier.md`, `waves/W2/spi--check.md`) — read specifically to avoid duplicating W2's sorted/bucket-grouped (`K-ii`/`K-iii`) and sequential run-graph (`merge3`+`dfs2`) constructors.
- **Captures:** exact SHA-256-verified replay of `x1` (233 Open blocks; TRAIN `ord < 117` = 117 blocks, `n = 105,298,817`, `r = 7,632,909`, `m = 13,042,101`, `scale = 2.0371`) and `distinct` (119 full blocks; DEV `ord % 50 == 0` = 60 blocks, `n = 53,996,782`, `r = 7,056,633`, `m = 12,148,478`, `scale = 2.1869`).
- **Frozen bars (`model/MODEL.md`, `waves/W2/spi--check.md`):**
  - Open removed stages (rule-4 basis): `110.42 [106.22, 131.32] ms x1`
  - Checked SPI consumer: `23.57 [18.29, 35.55] ms x1` (note: W1's unchecked `+61.4 ms x1` ceiling assumed a free constructor; checked free-constructor net is `79.78 ms x1`, **NOT** end-to-end)
  - Net admission bar: `9.80 ms x1`
  - Max all-in constructor budget: **`53.83 ms x1` (1.3x checked)** / **`77.05 ms x1` (1.0x)**
- **Non-duplication:** Did not rebuild `K-ii`/`K-iii` or `merge3`+`dfs2`. Focused on Lean 4 formalization, new structural reductions (mixed `P_L ∪ P_F` interval cover, minimal acyclic DAFSA, unique-interior-byte bound, Patricia compaction, degree-1 chain contraction, per-run distinct-word multiplicity, domain-vs-image gap law), safe generic semantics, and E1 primitive floors (including packed `u64` `F`-scatter).

## 1. Lean 4 Formalization (`lean/SpiFoundations.lean`)

Standalone, zero-Mathlib Lean `4.37.1` (matching `research/lean-bwt/lean-toolchain`), verified with exit `0`, zero warnings, zero `sorryAx`, and zero `Lean.ofReduceBool` across all 13 theorems (only standard axioms `propext`, `Classical.choice`, `Quot.sound`):

- **First-return bijection & tour equivalence:**
  - `FinPerm`, `exists_return_le_n` (constructive finite pigeonhole), `firstReturnTime_spec`, `firstReturn_left_inv`, `firstReturn_right_inv`.
  - `spi_tour_eq_psi_walk`: for **any** finite permutation `π`, arbitrary label function `L` (any byte `0..=255`, non-JSON, absent separators `V = 1`, all-separator `V = n`, `p_extra ∈ {false, true}`), and any predicate `inX`, walking `Ψ_X = π_X⁻¹` and concatenating `returnWord` reproduces the full `Ψ`-walk byte for byte.
  - `spi_covers_all_of_single_cycle`: single-cycle reachability on `π⁻¹` implies `Ψ_X` visits every `x ∈ X`.
- **Separator structure & `LF` monotonicity:**
  - `returnWord_sep_structure`, `sep_returnWords_prefix_free`: separator-terminated return words are strictly prefix-free.
  - `lfCount_strict_mono_same_byte`, `lfCount_step_eq_add_one`, `returnWord_lf_mono`: `LF` translates runs by `+1` and `LF_X` preserves `X`-rank order within equal-word groups.
- **Exact interval-partition & event lower bounds:**
  - `refines_card_ge`: `|C| ≥ |P|` whenever interval partition `C` refines `P`.
  - `common_refinement_card_eq`: `|P ⊓ Q| + shared(P, Q) + 1 = |P| + |Q|` (verified **117/117** on `x1` TRAIN and **60/60** on `distinct` DEV; recovers `B_LR/r = 1 - shared/r = 0.2188`!).
  - `bwd_cells_ge_max`: `E_bwd ≥ max(r, N_frag)`.
  - `mixed_cover_width_lb`: `n ≤ |C| · max_width` for any mixed `P_L ∪ P_F` interval cover.
  - `run_byte_mutation_distinct`: mutating any run byte changes `L` (`Ω(r)` read lower bound).
- **Executable reference semantics & exact counterexamples:**
  - `fullPsiDecodeRef` and `spiDecodeRef` enforce explicit safe refusals: `empty_input`, `bad_primary`, `multi_cycle` (including proper-divisor cycles caught during Lean verification on `",,,,,,,,"`), and `psi_cover_mismatch`.
  - `ce1_two_3cycles_sum_eq_n`: `L = "bb,,aa"` has two disjoint 3-cycles both hitting `,`, so `∑ τ(x) = 6 = n`, yet `LF` is **not** a single cycle.
  - `ce2_hidden_cycle_witness`: `L = ",ab", p = 1` has a hidden cycle `{2}` disjoint from `X`, so `Ψ_X` is a single cycle on `X`, yet `∑ τ(x) = 2 < 3 = n`.
  - `CE3`: valid `BWT("x,abx,ab")` has `L[p] = 'b'` (non-separator) and a strict-prefix return word (`p_extra` breaks prefix-freeness).
  - `CE4`: valid `BWT("ab,aa:ab,ac:ab,ad,")` has `hasDomGap = false, hasImgGap = true` (domain contiguity for separator-terminated words vs image-side `LF_X` interleaving).
  - `runAllChecks`: 16/16 valid/malformed/binary/absent-sep/all-sep cases pass with exact agreement.

## 2. E0 Structural-Reduction Census (`x1` TRAIN 117 & `distinct` DEV 60)

All counts from `out/census-x1-train.jsonl` and `out/census-distinct-dev.jsonl` (`out/summary-*.txt`). Every extracted word passed an exact last-byte assertion; the Lean identity `|P_L ⊓ P_F| + shared + 1 = 2r` passed **177/177**.

### 2.1 Run-Graph & Mixed Interval-Cover Bounds

| metric | x1 TRAIN (117 blks) | distinct DEV (60 blks) |
|---|---:|---:|
| `r` (mean / blk; `M x1`) | 65,239 (`15.549 M`) | 117,611 (`15.432 M`) |
| `lf_single / r` | 0.9296 | 0.9323 |
| `psi_single / r` | 0.9075 | 0.9021 |
| `shared_LF / r` | 0.7812 | 0.7295 |
| `|P_L ⊓ P_F| / r` (`1 + B_LR/r`) | **1.2188** | **1.2705** |
| **`min_mixed_cover(P_L ∪ P_F) / r`** | **0.7974** (min 0.7658; `12.398 M x1`) | **0.7481** (min 0.6769; `11.545 M x1`) |
| `contracted_nodes / r` (non-pass-through) | 0.3751 | 0.4268 |
| `chains / r` | 0.1395 | 0.1428 |
| chain length p50 / p90 / max (`>16`) | 3 / 11 / 51 (2.6%) | 2 / 10 / 83 (3.0%) |

### 2.2 Dictionary Factorizations: DAFSA, Unique-Interior Bytes, Patricia, LZ77

| class | split | `V/m` | `pc/m` | `D/blk` | `Lambda` KiB | `pref/r` | `suf/r` | `daf_S/r` | `daf_E/r` | `daf_E/Lam` | `pat/r` | `u_int/r` | `lz/Lam` | `domGap` | `imgBrk/pc` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `,` | x1 | 0.2723 | 0.0585 | 3,619 | 153.1 | 1.235 | 2.038 | 0.880 | **0.934** | 0.389 | 0.081 | **0.783** | 0.276 | **0** | 0.894 |
| `:` | x1 | 0.3905 | 0.0634 | 3,768 | 143.0 | 1.513 | 1.561 | 0.855 | **0.909** | 0.405 | 0.085 | **0.740** | 0.299 | **0** | 0.921 |
| `,:` | x1 | 0.6628 | 0.0696 | 3,670 | 108.5 | 1.104 | 1.406 | 0.815 | **0.866** | 0.509 | 0.083 | **0.724** | 0.388 | **0** | 0.933 |
| `,[` | x1 | 0.3133 | 0.0590 | 3,616 | 149.1 | 1.197 | 2.014 | 0.879 | **0.932** | 0.398 | 0.081 | **0.783** | 0.283 | **0** | 0.895 |
| `,` | dist | 0.1523 | 0.0669 | 6,936 | 277.9 | 1.462 | 1.917 | 0.977 | **1.034** | 0.427 | 0.087 | **0.864** | 0.255 | **0** | 0.932 |
| `:` | dist | 0.2172 | 0.0710 | 7,943 | 267.3 | 1.597 | 1.600 | 0.940 | **1.003** | 0.431 | 0.099 | **0.779** | 0.273 | **0** | 0.940 |
| `,:` | dist | 0.3695 | 0.0845 | 7,112 | 185.7 | 1.145 | 1.289 | 0.863 | **0.913** | 0.565 | 0.092 | **0.742** | 0.376 | **1*** | 0.967 |
| `,[` | dist | 0.1750 | 0.0686 | 6,904 | 257.0 | 1.319 | 1.873 | 0.975 | **1.031** | 0.461 | 0.086 | **0.867** | 0.275 | **0** | 0.936 |

*`domGap = 1` witness (`distinct` block `2750`, class `,:`): the unique `p_extra` word `b'"val'` (len 4, no separator) sits at X-rank `48,137` and splits the separator-terminated word `b'"value",'` (len 8, X-ranks `..48,136` and `48,138..`). Across all `177 × 4 = 708` block-class runs, **zero** separator-terminated words ever had a domain gap — matching Lean `sep_returnWords_prefix_free` and `CE3`.*

### 2.3 Per-Run Distinct-Word Multiplicity (`out/word-mult-x1.jsonl`, 12 x1 TRAIN blocks)

Pooled (`r = 819,491`, `Lambda = 1,946,285 = 2.375 r`):
- Unique `(run, word)` pairs: `1,892,595` (**`2.309 r`**, nearly equal to `Lambda`!).
- **`82.7%`** of `L`-runs appear in **exactly 1 distinct word**; `10.0%` in 2; `3.8%` in 3–4; `3.5%` in `≥ 5`.

## 3. E1 Cachegrind Primitive Floors (`floor-probe/`, 24 x1 TRAIN blocks, `r = 1,596,718`)

Exact match to W2's 24-block sample (`1,596,718` runs), i9 geometry (`--I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 --cache-sim=yes --branch-sim=yes`), frozen `MODEL.md` conversion (`Ir/4 × 0.2048 + Bcm × 3.65 + L2_hit × 1.33 + L3_hit × 4.45`), scaled to `r_x1 = 15.549 M`:

| kernel | `Ir/r` | `L2r/r` | `L2w/r` | `Bcm/r` | `iss+b/r` | `all-in/r` | `x1` (iss+b) | `x1` (all-in) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `kernel_read_floor` (4B packed read + 256-hist) | 7.51 | 0.063 | 0.000 | 0.0001 | 0.38 ns | 0.66 ns | 6.0 ms | **10.3 ms** |
| `kernel_lfst_seq` (sequential `lfst` write, no scatter) | 12.00 | 0.073 | 0.063 | 0.0000 | 0.61 ns | 1.23 ns | 9.6 ms | **19.1 ms** |
| `kernel_packed_u64_scatter` (8B `F`-order scatter) | 15.76 | 0.152 | 0.127 | 0.0001 | 0.81 ns | 2.06 ns | 12.6 ms | **32.0 ms** |
| `kernel_packed_single_in` (packed input + 8B scatter) | 19.76 | 0.184 | 0.127 | 0.0001 | 1.01 ns | 2.40 ns | 15.7 ms | 37.4 ms |
| `kernel_f_scatter` (split `2× u32` `F`-order scatter) | 22.64 | 0.207 | 0.126 | 0.0001 | 1.16 ns | 2.67 ns | 18.0 ms | 41.6 ms |
| `kernel_seq_psi_row` (2-ptr L-vs-F merge, no target ID) | 53.00 | 0.306 | 0.068 | 0.2295 | 3.55 ns | 5.23 ns | **55.2 ms** | **81.4 ms** |
| `kernel_sample_lookup` (`n/16` sample + target ID) | 114.60 | 0.755 | 0.110 | 1.4454 | 11.14 ns | 15.58 ns | 173.3 ms | 242.3 ms |

Packing `(st, ln)` into `u64` genuinely saves `-23%` over split `2× u32` scatter (`41.6 → 32.0 ms x1`, zero mispredicts), yet **`kernel_lfst_seq` + `kernel_packed_u64_scatter` alone consumes `51.1 ms x1` (95% of the `53.83 ms` checked budget)** before resolving a single target run, building a single word, or wiring a single piece.

## 4. Final Proof-and-Price Ranking Against the Frozen `9.80 ms x1` Bar

Checked constructor budget: **`53.83 ms x1`** (`(110.42 - 9.80) / 1.3 - 23.57`); 1.0x budget: `77.05 ms x1`.

| family / reduction | unit count (`M x1`) | max ns/unit (chk / 1.0x) | measured / lower-bound cost (`ms x1`) | status |
|---|---:|---:|---:|---|
| W1 plain SPI (forward `,`) | 28.58 M cells | 1.88 / 2.70 | 194.6 (net −98.9) | STOP (W1) |
| W2 `spi-cell-kernel` `K-iii` (sorted DFS) | 28.58 M cells | 1.88 / 2.70 | 552.8 (chk net −638.8) | STOP (W2) |
| W2 `spi-cell-kernel` `K-floor` (idealized 40 Ir) | 28.58 M cells | 1.88 / 2.70 | 181.7 (net −86.1) | STOP (W2) |
| W2 `spi-forest-kernel` (`merge3` + `dfs2`) | 15.55 r + 28.58 ev | 1.02 / 1.83 ev | 386.5 (chk net −422.7; +6.6 guard) | STOP (W2) |
| W2 retained-set frontier (best `,[`) | 27.3 M cells | 1.87 all-in | net −28.2 (at lookup floor) | STOP (W2) |
| **Minimal DAFSA (prefix+suffix) [new]** | **14.52 M edges** | **3.71 / 5.31** | **even at 3.85 K-floor: 55.9 + `u64` scatter 32.0 = 87.9+** | **STOP (bound)** |
| **Unique-interior bytes (oracle split) [new]** | **12.17 M bytes** | **4.42 / 6.33** | **oracle lower bound only; ≥ `0.783 r` bytes unshared** | **STOP (bound)** |
| **Optimal mixed cover `P_L ∪ P_F` [new]** | **12.40 M intervals** | **4.34 / 6.21** | **oracle lower bound only; ≥ `0.797 r` intervals** | **STOP (bound)** |
| **Two-pass `lfst` + packed `u64` scatter [new]** | **15.55 M runs** | **3.46 / 4.96** | **51.1 ms before ANY target lookup / trie / dict** | **STOP (E1 floor)** |
| **2-ptr `seq_psi_row` (no target ID) [new]** | **15.55 M runs** | **3.46 / 4.96** | **55.2 ms iss+b / 81.4 ms all-in** | **STOP (E1 floor)** |
| **Compressed dictionary (LZ77 `0.276 Λ`) [new]** | 42 KB / blk | consumer only | shrinks `+2.05` residency, does not cut constructor | note only |
| **Safe generic fallback contract** | — | — | `empty`, `p ≥ n`, multi-cycle (`∑τ ≠ n` OR `cur` revisits), `G1*`, `V < 256` → Open | **verified** |

## 5. Generic Semantics & Safe Fallback Contract

No corpus-specific assumptions are permitted in dispatch:
- Arbitrary bytes `0..=255`, non-JSON text, absent separators (`V = 1, pieces = 1`), and all-separator blocks (`V = n`) are all exact under `spiDecodeRef` (verified in Lean and Python).
- Every malformed or out-of-contract input refuses cleanly to Open's route: `n == 0`, `p >= n`, `∑ τ != n` (catches hidden cycles missing `X`, `CE2`), cycle length/emitted bytes `!= n` or `taken > V` (catches `∑ τ == n` multi-cycles, `CE1`), `G1*` (adjacent 1-byte separator runs `≥ 4`, noting cross-word detection required for `abc,,,,def`), and `p_extra` strict-prefix splits (`CE3`, real witness `distinct 2750 cc`).
- Any bounded-arena constructor must guard child fan-out per node (W2 `spi--check.md` §6.2), not once per frame.

## 6. Reopen Condition

Only reopen SPI construction if an exact, malformed-safe operation emerges that:
1. builds the `pieces` (`1.55 M x1`, `≤ 34.7 ns/piece` chk) or `D` words (`0.86 M x1`, `≤ 62.4 ns/word` chk) **without** materializing `r`-sized run-to-run transitions or traversing the `0.783 r` unique-interior dictionary bytes via random lookups, **OR**
2. operates in a fundamentally different representation (e.g., front-emitted separator-anchored records) that avoids the `51.1 ms` `lfst` + `F`-scatter floor **and** stays under `≤ 1.02 ns/event` checked (vs `11.07 ns` measured in W2).
