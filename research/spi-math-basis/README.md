# Mathematical and Algorithmic Basis of Separator-Parse Inverse BWT (SPI)

**Status:** Independent research, formalization, census, and refutation synthesis (branch `research/spi-math-basis`, cut from `origin/master` `d870a2a5`).  
**Scope:** Strictly read-only with respect to the live Claude UC campaign (`claude/focused-mayer-sr9l03`), no production merges, no heavy CI, no i9 dispatch. Uses x1 **TRAIN** only (`ord < 117`, 117 blocks); **HELD** (`ord >= 117`) was never read.  
**Inputs pinned:**
- W0 checkpoint: `b95d013c` (corpora, captures verified by SHA-256 against `captures/x1.sha256`, `MODEL.md` bar `9.80 ms x1 net`, traffic cap `3.39 B/B`).
- W1 closure checkpoint: `43970de3` (`model/CLOSURES.md`, `waves/W1/interval-maps.md`, `waves/W1/RANKING.md`; unchecked consumer free-constructor ceiling `+61.4 ms x1`).
- W2 interim checkpoint: `af460534` (`waves/W2/spi--check.md` — **checked** consumer `23.57 [18.29, 35.55] ms x1`, removed rule-4 basis `110.42 [106.22, 131.32] ms x1`, free-constructor checked ceiling **`+79.78 ms x1`**, admission budget **`<= 53.83 ms x1` checked** / `<= 77.05 ms x1` at 1.0x; `spi-cell-kernel` K-ii/K-iii and `spi-forest-kernel` `merge3 + dfs2` **STOP**).

> **Important framing:** Neither W1's unchecked `+61.4 ms x1` nor W2's checked `+79.78 ms x1` is measured end-to-end performance. Both assume a **free constructor**. This work does **not** duplicate W2's sorted/bucket-grouped (`spi-cell-kernel`) or sequential run-graph (`spi-forest-kernel`) constructors.

---

## 0. Executive Verdict

**VERDICT: SPI remains CLOSED (STOP) on all tested and newly analysed constructor factorizations.**  
No alternative factorization beats the `53.83 ms x1` checked constructor admission budget (or even the `77.05 ms x1` 1.0x budget) once the entire constructor + consumer + safe fallback is priced against the frozen `9.80 ms x1` net bar:

- **Formal basis established (Lean 4.37.1, 0 `sorry`, 0 non-standard axioms):** Exact generic semantics for arbitrary ordered bytes (including non-JSON, binary, multi-byte separators, absent separators, periodic and malformed non-single-cycle columns), `LF` monotonicity & bucket interval law, exact `Q'` closed form (**1 piece if `L[p] = c`, else ≤ 3 contiguous monotone shift pieces**), prefix-free word-lex = byte-lex isomorphism, `X_L`/`X_F` first-return conjugacy, exact **necessary-and-sufficient** `psi_cover == n` single-cycle certificate, and tightened boundary-intersection cell lower bound.
- **New structural finding on 117 real Open blocks (`G_fwd` contraction & `LF^k` correlation):** `88.96%` of all `L`-runs have `in_deg == 1 ∧ out_deg == 1` in `G_fwd` (`contracted_V = 0.1104 r`, `contracted_E = 0.3292 r`, `0` pure unary cycles). Single-run survival is **heavily correlated** along JSON phrases (`LF^16 = 85.31%`, `LF^64 = 79.45%`, vs i.i.d. `0.93^16 = 31.1%`). The compacted Patricia prefix trie has only `0.0811 r` nodes (`1.462 D`), and `zlib(W)` is only `30.2%` of flat `Λ = 156.7 KiB/blk`.
- **Why even this fails to break the constructor floor (measured in E1 Cachegrind, i9 geometry):**
  1. **Reopen condition #1 refuted (`<= 4 B/run` packed graph, `<= 22 Ir/run` merge):** Our ultra-lean `#![forbid(unsafe_code)]` 4 B/run `compact_4b_merge` pays **`62.60 Ir/run`, `0.236 Bcm/run`, `0.339 L2mr/run` = `4.55–5.07 ns/run` = `70.7–78.9 ms x1`** *before any walk, trie, dictionary, guard, or piece sort* (`131%–147%` of the `53.83 ms x1` checked budget). Even a pure Pass 1+2 histogram + F-bucket scatter (`f_order_count_pass`, zero edge writeback) costs `29.01 Ir/run` = `26.4–30.0 ms x1` (`13.01 Ir/run` / `13.7 ms x1` excluding Rust bounds checks).
  2. **Dictionary materialization lower bound (`oracle_dict_spell_4b`):** Even with a **free oracle** supplying every distinct word's starting `(row, rid, len)` on our 4 B/run graph, spelling `Λ = 37.39 M` B x1 costs **`63.59 Ir/B`, `0.580 Bcm/B`, `1.341 L2mr/B` = `7.16–9.22 ns/B` = `267.7–344.8 ms x1`** (using binary search on the 7% non-single runs; not inflated by a linear scan).
  3. **16-bit run-ID overflow:** `28/117` TRAIN blocks (`23.9%`) have `r > 65,536` (`max_r = 136,178`), so a fixed 16-bit global `target_run` overflows on ~1/4 of blocks. Byte-local run IDs fit in 13 bits (`max_rb = 8,478`, Shannon entropy `11.68` bits/run vs `15.24` global / `15.20` delta), but require storing or inferring the target byte (`5.02` bits/run).
  4. **Traffic direction unchanged:** Working set remains above the 2 MiB L3 share with 0.88 MiB output (`s4` credit = 0; W2 `spi--check` measured `>= +2.37 B/B` DRAM delta).

---

## 1. Lean 4.37.1 Formal Basis (`lean/SpiRef.lean`)

Self-contained, zero-dependency Lean 4.37.1 file (`lean research/spi-math-basis/lean/SpiRef.lean` exits 0 in ~4 s). Verified with `#print axioms`: **zero `sorryAx`, zero `Lean.ofReduceBool` (no `native_decide`)**; every theorem uses only standard axioms (`propext`, `Quot.sound`, `Classical.choice`, or none).

### Proved Theorems

| Theorem | Statement |
|---|---|
| `lf_order_preserving_on_sep` | On `{y \| L[y] = c}`, `lfAt L` is strictly increasing: `i < j → lfAt L i < lfAt L j`. |
| `lf_sep_in_bucket` | Every `y` with `L[y] = c` maps into `[countLt L c, countLt L c + countEq L c)`. |
| `lf_lt_bucket_of_sym_lt` / `lf_ge_bucket_end_of_sym_gt` | Rows with `L[p] < c` map strictly before the `c`-bucket; rows with `L[p] > c` map at or after its end. |
| `q_prime_eq_one_piece` | When `L[p] = c` (or `c` is absent, `V = 1`), the `X_L → X_F` coupling `Q' = id` (**1 piece**). |
| `q_prime_formula_pieces_le_three` | For arbitrary `V > 0`, `a < V`, and `cmp : Ordering`, `Q'` splits `[0, V)` into **≤ 3 contiguous monotone shift pieces** (closed-form formula given explicitly). |
| `prefix_free_sep_words` | Valid `c`-terminated words (`body ++ [c]` with `c ∉ body`) are prefix-free. |
| `word_lex_iff_byte_lex` | Byte-lexicographic order on flattened `c`-terminated word sequences equals word-lexicographic order for **any** byte ordering of `c` (smaller, larger, or strictly between word bytes). |
| `firstReturn_conj_iff` | `LF` conjugates `firstReturn Ψ X_L` to `firstReturn Ψ X_F` (`X_F = LF(X_L)`) with identical return times and conjugate destinations. |
| `psi_cover_length_le_n` | Any first-return orbit to `p` returning in cumulative steps `S` satisfies `S ≤ n`. |
| `psi_cover_eq_n_iff_surjective` | **`psi_cover = S = n` iff every row `y < n` lies in the single orbit of `p`** (exact necessary-and-sufficient certificate ruling out hidden cycles). |
| `cell_refinement_lower_bound` | Common refinement of two interval partitions with interior boundary sets `bp` (`r - 1`) and `bq` (`N_frag - 1`) satisfies `cells + \|bp ∩ bq\| = r + N_frag - 1` and `cells ≥ max(r, N_frag)`. |

### Kernel-Checked Generic & Adversarial Witnesses (`by decide`)

| Witness | Case | Result |
|---|---|---|
| `ex_json_eq_roundtrip`, `ex_json_eq_qprime_id` | JSON-like block, `L[p] = ','` | `Q' = id` (1 piece), byte-exact match to `directPsiWalk` |
| `ex_json_ne_qprime_not_id`, `ex_json_ne_roundtrip` | JSON-like block, `L[p] ≠ ','` | `Q' ≠ id` (counterexample to naive `Q' = id`), byte-exact with `Q'` |
| `ex_bin_qprime_three_pieces`, `ex_bin_roundtrip` | Non-JSON binary (`0x00, 0xFF, 0x2C, 0x01`) | `Q' = [1, 0, 2]` (3 interior pieces), byte-exact |
| `ex_absent_sep_roundtrip` | Absent separator (`0x7B`) | `V = 1, Q' = [0], pieces = 1, D = 1`, byte-exact |
| `ex_multibyte_sep_roundtrip` | Multi-byte class `{0x00, 0x2C}` | Byte-exact |
| `ex_malformed_hidden_nonsep_rejected` | `L = [44, 97, 98, 97]`, `p = 0, c = 44` | `cycleLen = 1 == V` **passes**, `psiCover = 1 < 4 = n` **rejects** |
| `ex_malformed_hidden_sep_rejected` | `L = [44, 44, 97]`, `p = 0, c = 44` | `cycleLen = 1 < 2 = V`, `psiCover = 1 < 3 = n` → rejected |
| `ex_all_sep_periodic_rejected` | `L = [44, 44, 44]`, `p = 0, c = 44` | `cycleLen = 1 < 3 = V`, `psiCover = 1 < 3 = n` → rejected |
| `ex_valid_nonjson_roundtrip` | Valid 4-cycle `[255, 0, 1, 2]`, `sep = 0xFF` | Byte-exact |

*Orientation note captured by Lean:* `directPsiWalk` starts at `lf(p)` (whose `F`-byte is `L[p] = T[n-1]`), so rotating the output left by 1 recovers canonical `T[0..n-1]`.

---

## 2. Full 117-Block x1 TRAIN Census (`out/census_train117.json`)

Captures read-only from `/tmp/uc-work/data/x1` (verified against `captures/x1.sha256` from `43970de3`). All 117 blocks (`ord < 117`) reproduced W1's exact totals (`n = 105,298,817`, `m_open = 13,042,101`, `r = 7,632,909`, `mean r = 65,238.5`, `V/m = 0.2723`, `p_self/m = 0.0585`, `D = 3,619.0/blk`, `N_pre/r = 1.235`, `N_suf/r = 2.038`, `single_out = 0.9296`, `single_in = 0.9075`).

### 2.1 New Structural Measurements (`c = ','` unless noted)

| Metric | Value | Significance |
|---|---:|---|
| `Q'` piece histogram (`','`, 117 blks) | `3`: 107, `1`: 9, `2`: 1 | Mean `2.838`; max `3` across all 351 `(block × {',' , ':' , '"'})` checks (0 exceptions vs Lean Theorem 3) |
| `N_frag / r` | `2.0380` | Backward suffix-fragment lower bound |
| `shared_b / r` (`\|B_L ∩ B_frag\| / r`) | `0.7978` | 79.8% of `L`-run boundaries coincide with fragment boundaries |
| **`frag_cells / r` (Theorem 8 exact)** | **`2.2402`** | **+9.9% tighter** than `max(r, N_frag)/r = 2.0380` |
| `edges_gfwd / r` | `1.2188` | Average out-degree of `L`-run in `G_fwd` |
| `unary_share` (`in == 1 ∧ out == 1`) | **`0.8896`** | Nearly 89% of `L`-runs are contractible degree-2 pass-throughs |
| `contracted_V / r` | **`0.1104`** | Only `7,203` non-unary vertices/blk (`1.72 M` x1) |
| `contracted_E / r` | **`0.3292`** | `21,475` contracted edges/blk (`5.12 M` x1) |
| `pure_unary_cycles` | **`0`** | Zero disconnected unary cycles in all 117 blocks |
| `mean_chain_len` / `max_chain_len` | `3.28` / `52` | Average chain between non-unary vertices |
| `LF^k` single-run survival (`k = 1,2,4,8,16,32,64`) | `0.930, 0.912, 0.890, 0.871, 0.853, 0.836, 0.795` | Strongly correlated (vs i.i.d. `0.93^16 = 0.311`), yet still fails to lower `merge` below `r` |
| `Lambda` / `zlib(W)` (flat dict vs level-6 DEFLATE) | `156.7 KiB` / `47.4 KiB` (**30.2%**) | 70% of flat `Λ` is redundant prefix/substring repetition |
| `N_pat_pre / r` (`N_pat_pre / D`) | `0.0811` (`1.462 D`) | Compacted Patricia prefix trie = `5,292` nodes/blk |
| `N_pat_suf / r` | `0.0782` | Compacted Patricia suffix trie = `5,100` nodes/blk |
| `r_le_65536` (`min_r` / `max_r`) | `76.1%` (`47,958` / `136,178`) | **23.9% of blocks overflow 16-bit global run IDs** |
| `max_rb_overall` | `8,478` | Byte-local run IDs fit in **13 bits** |
| Entropy: `run_len` / `run_byte` | `1.93` / `5.02` bits/run | Run metadata floor ~`6.95` bits/run |
| Entropy: `target_run` / `delta` / `byte_local` | `15.24` / `15.20` / `11.68` bits/run | Delta encoding saves only `0.04` bits/run (globally pseudorandom) |
| `long_gt16` / `long_gt64` visit share | `83.96%` / `5.34%` | Confirms W1's long-word regime |

### 2.2 Two-Byte Separators (12-block TRAIN sample)

| Pattern | `V/m` | `p_self/m` | `D/blk` | `Λ/blk` | `Λ/r` |
|---|---:|---:|---:|---:|---:|
| `",` | `0.1601` | `0.0433` | `2,537` | `200.1 KiB` | `3.77` |
| `":` | `0.4171` | `0.0582` | `3,220` | `133.7 KiB` | `2.52` |
| `"}` | `0.1018` | `0.0340` | `2,243` | **`420.0 KiB`** | **`7.91`** |
| `":{"` | `0.0857` | `0.0284` | `1,819` | **`332.5 KiB`** | **`6.26`** |

Sparser 2-byte separators reduce `p_self/m` only modestly (`0.058 → 0.028`) while exploding `Λ` up to `7.91 r`.

### 2.3 Generic / Non-JSON / Adversarial Suite

From `out/census_train117.json` (`synthetic_suite`) and `rust_probe synthetic`:
- **English prose (`' '`, `n=1,560`, `r=56`):** `V=320, p_self=14, D=12, Λ=59`, `Q'=3`, `frag_cells/r = 1.125`.
- **Binary protobuf-like (`0x0A`, `n=1,600`, `r=1,293`):** `V=105, p_self=105, D=105, Λ=1,600` (zero repetition — dictionary equals entire block!).
- **Uniform random 1 KiB (`','`):** `V=4, p_self=4, D=4, Λ=1,024` (no compression).
- **Absent separator (`0x7B`, Rust `synthetic absent_sep_ok`):** `V=1, p_self=1, D=1, Λ=n` (single orbit return word recovers `T` exactly!). *(Note: in the Python random-byte `proto` fixture, `0x7B` happened to occur 3 times, giving `V=4`.)*
- **Comma-dense adversarial (`n=800, r=7`):** `V=400, p_self=5, D=5, Λ=10`.
- **Malformed columns:** `hidden_nonsep`, `hidden_sep`, and `all_sep_periodic` all rejected cleanly.

**Dispatch invariant:** No corpus-specific or JSON-specific assumption is valid. Any SPI path must retain safe fallback to Open on `V < 256`, `D > stop`, `G1*`, `CAP`/`MAXD`, and `psi_cover != n`.

---

## 3. Measured Primitive Costs (`rust_probe/`, Valgrind Cachegrind at i9 Geometry)

Isolated `#![forbid(unsafe_code)]` Rust crate (`rust_probe/`, zero external crates, independent of W2). Verified **byte-exact on all 117/117 TRAIN blocks** (`tot_r = 7,632,909`, `single_share = 0.9296`) and all 5 synthetic/malformed cases.

Cachegrind geometry: `I1 = 32 KiB/8w`, `D1 = 32 KiB/8w`, `LL = 256 KiB/4w` (L2 run) and `LL = 2 MiB/16w` (L3 run). Sample: 6 evenly spaced TRAIN blocks (`0, 20, 40, 60, 80, 100`), 5 reps each (`tot_r = 1,702,585`, `tot_Lambda = 4,214,815`). Prices follow frozen `MODEL.md`: `4-wide issue = Ir/4 × 0.2048 ns`, `Bcm = 3.65 ns`, `L2 = 1.33 ns (MLP) / 2.87 ns (dep)`, `L3 = 4.45 ns (MLP) / 14.0 ns (dep)`, `L3mw = 0.61 ns`. Scaled to x1 (`r_x1 = 15.549 M`, `Λ_x1 = 37.35 M B` for `','`).

| Primitive (unit) | `Ir/u` | `Bc/u` | `Bcm/u` | `D1mr/u` | `L2mr/u` | `L3mr/u` | `ns/u` MLP / dep | **x1 ms** MLP / dep |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `f_order_count_pass` (`r`, Pass 1+2 scatter only) | `29.01` | `8.00` | `0.0001` | `0.157` | `0.149` | `0.000` | `1.70` / `1.93` | **`26.4` / `30.0`** |
| `compact_4b_merge` (`r`, 4 B/run `edge4` builder) | `62.60` | `16.00` | `0.2362` | `0.346` | `0.339` | `0.000` | `4.55` / `5.07` | **`70.7` / `78.9`** |
| `oracle_dict_spell_4b` (`Λ`, free word-start oracle, bsearch) | `63.59` | `11.42` | `0.5803` | `3.984` | `1.341` | `0.000` | `7.16` / `9.22` | **`267.4` / `344.4`** |

### Self-Audit Corrections Applied
1. **Linear scan removed from `lf_step_with_edge4`:** An initial probe scanned linearly on the 7% non-single runs (`142.7 Ir/B` on bid 40 due to wide runs). Replaced with `partition_point` binary search before recording final numbers.
2. **Multi-file Cachegrind summation:** `cg_annotate`'s `File:function summary` splits inlined `core::slice` checks (bounds checks & `partition_point`) out of `main.rs`. Our initial parser matched only the first line (yielding bogus `0.0000` `D1mr` on `bench-spell` and undercounting `Bc` on `bench-count`/`bench-merge`). Fixed to sum all matching lines across all files.
3. **Bounds-check sensitivity (reported explicitly):** Safe-Rust bounds checks contribute `~16 Ir/r` (`8 Bc/r`) in `f_order_count_pass` and `~29.6 Ir/r` (`16 Bc/r`) in `compact_4b_merge` (observed `main.rs`-only slice: `13.01` and `33.02 Ir/r`). **Even with 100% of bounds checks elided**, `compact_4b_merge` costs `33.02 Ir/r (1.69 ns) + 0.236 Bcm (0.86 ns) + 0.339 L2mr (0.45 ns MLP / 0.97 ns dep) = 3.00–3.52 ns/r =` **`46.6–54.7 ms x1`** — **consuming 87%–102% of the entire `53.83 ms x1` checked constructor budget before any walk, trie, dictionary, guard, or piece sort.**
4. **Why `L3mr = 0.000` is strictly optimistic:** Single-process Cachegrind uses an exclusive 2 MiB LL with no 0.88 MiB output stream and no 10-worker contention, so real i9 L3 misses can only increase these lower bounds.

---

## 4. Final Proof-and-Price Ranking Against the Frozen 9.80 ms x1 Bar

Reference consumer budgets (from W1 `43970de3` and W2 `spi--check.md` `af460534`):
- **Removed Open stages (rule-4 basis):** `110.42 [106.22, 131.32] ms x1`.
- **Checked SPI consumer (spelling B):** `23.57 [18.29, 35.55] ms x1` (free-constructor ceiling **`+79.78 ms x1`**; W1 unchecked estimate was `+61.4 ms x1`).
- **Frozen admission bar:** `9.80 ms x1 net` ⇒ requires total all-in constructor **`<= 53.83 ms x1`** (with 1.3x bookkeeping margin) or **`<= 77.05 ms x1`** (at 1.0x).

| Rank / Family | Source | Constructor x1 (ms) | Net x1 vs `53.83` budget | Traffic (`s4`) | Verdict |
|---|---|---:|---:|---|---|
| **SPI consumer only (free constructor)** | W2 `spi--check` (W1 `+61.4` unchecked) | `0` (unrealised) | `+79.78` ceiling | — | Composition target only |
| **Compact 4 B/run `edge4` merge alone** (no walk/dict) | This work (E1 CG, safe Rust) | **`70.7–78.9`** (`46.6–54.7` unchecked floor) | Fails before walk/dict | `>= 2.0 MiB` w/ output | **STOP** (refutes reopen #1) |
| **F-order count+scatter alone** (no edges/walk/dict) | This work (E1 CG, safe Rust) | **`26.4–30.0`** (`13.7` unchecked floor) | Leaves `<= 27 ms` for everything | — | Floor component only |
| **Oracle dictionary spell (`4 B/run`, free starts)** | This work (E1 CG, safe Rust) | **`267.4–344.4`** | **-214 to -291** | Worse | **STOP** (dict floor alone >> budget) |
| **W1 B2 run-forest fast-forward (inventor)** | W1 `43970de3` | `159.25` (unmeasured) | `-63.63 [-267.7, +5.88]` | `~+2.0 B/B` | **STOP** |
| **W1 B1 plain forward cell (inventor)** | W1 `43970de3` | `194.56` (unmeasured) | `-98.94 [-321.4, -35.0]` | `~+1.3 B/B` | **STOP** |
| **W2 B1 run-forest DFS (`merge3 + dfs2`, guarded)** | W2 `af460534` (`spi--check`) | `393.16` (E1 CG, checked) | **`-431.33 [-665.3, -106.6]`** | `>= +2.37 B/B` | **STOP** |
| **W2 K-iii cell DFS (sorted node groups)** | W2 `af460534` (`spi--check`) | `552.8` (E1 CG, checked) | **`-638.8 [-1072.5, -172.2]`** | `>= +2.0 B/B` | **STOP** |
| **2-byte separators (`",`, `":`, `"}`, `":{"`)** | This work (12-blk census) | Worse (`Λ = 134–420 KiB`) | Dominated by single-byte `,` | Worse | **STOP** |

### Tight Remaining Reopen Condition

SPI cannot clear `9.80 ms x1 net` through *any* constructor that:
1. builds a per-`L`-run transition table (`>= 46.6 ms x1` even at 4 B/run, zero bounds checks, zero walk), OR
2. materializes flat `Λ` dictionary bytes by traversing a run graph (`>= 267 ms x1` measured with a free word-start oracle; even a hypothetical zero-branch 1-L2-hit/byte lower bound is `53.6 ms x1` before issue).

Reopen **only** if a genuinely different representation emits `(Ψ_{X_F}, dict)` with work proportional to **words or pieces** (`D ≈ 3,619/blk`, `0.863 M x1`, `<= ~62 ns/word`; `p_self ≈ 6,516/blk`, `1.577 M x1`, `<= ~34 ns/piece`), **without** materializing `r`-sized run tables or traversing `Λ` bytes randomly, **and** keeps peak working set + 0.88 MiB output under 2 MiB (`<= 3.39 B/B`).

---

## 5. Reproduction

```sh
# 1. Verify Lean 4.37.1 formalization & axiom audit (0 sorry, 0 extra axioms)
lean research/spi-math-basis/lean/SpiRef.lean

# 2. Run 117-block x1 TRAIN mathematical census + synthetic suite (read-only UC_DATA)
python3 research/spi-math-basis/scripts/spi_math_census.py \
  --data /tmp/uc-work/data/x1 \
  --out research/spi-math-basis/out/census_train117.json

# 3. Build, test synthetic/malformed cases, and verify 117/117 byte-exactness in safe Rust
RUSTUP_AUTO_INSTALL=0 cargo build --release \
  --manifest-path research/spi-math-basis/rust_probe/Cargo.toml \
  --target-dir research/spi-math-basis/rust_probe/target
research/spi-math-basis/rust_probe/target/release/spi-math-basis-probe synthetic
research/spi-math-basis/rust_probe/target/release/spi-math-basis-probe verify /tmp/uc-work/data/x1

# 4. Run i9-geometry Cachegrind primitive measurements (multi-file summed)
python3 research/spi-math-basis/scripts/run_cg.py
```

## 6. Files

- `lean/SpiRef.lean` — zero-dependency Lean 4.37.1 reference semantics, proofs, witnesses, axiom audit.
- `scripts/spi_math_census.py` — 117-block x1 TRAIN census & generic/adversarial suite.
- `scripts/run_cg.py` — exact i9-geometry Valgrind Cachegrind harness & multi-file parser.
- `rust_probe/` — `#![forbid(unsafe_code)]` Rust primitive probe (no external crates; `target/` gitignored).
- `out/census_smoke3.json`, `out/census_train117.json`, `out/cg_primitives.json` — measured JSON outputs.
