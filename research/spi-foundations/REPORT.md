# Mathematical and Algorithmic Basis of Separator-Parse Inverse BWT (SPI)

**Verdict: STOP (independent mathematical refutation + checked foundation), with verified Lean 4 executable semantics, exact structural invariants, tight event lower bounds, and E1 refutation of alternative factorizations.**

This investigation builds read-only on `claude/focused-mayer-sr9l03` W0 (`b95d013c`), W1 (`43970de3`), and W2 interim (`af460534`) without modifying that campaign or duplicating W2's bucket-grouped cell kernel (`spi-cell-kernel`) or sequential run-graph DFS (`spi-forest-kernel`). All empirical measurements strictly use the TRAIN split (`x1 ord < 117`, read-only from `UC_DATA`); no HELD block was read.

**Key headline vs the frozen 9.80 ms x1 net bar:**
- W1's unchecked consumer ceiling was `+61.4 ms x1` (free constructor). W2's checked consumer (`spi-consumer` + `spi--check`, spelling B, rule-4 removed basis `110.42 ms x1`, consumer `23.57 ms x1`) gives a checked free-constructor ceiling of **`79.78 ms x1`**, leaving a maximum constructor budget of **`53.83 ms x1` (checked 1.3× margin)** or **`77.05 ms x1` (1.0× margin)**.
- Even the most aggressive new structural reduction found here (`out_deg == 1` core / `1→1` chain contraction, shrinking the DFS graph **8.7–10.2×** and DFS events **2.53–3.06×**) still hits an **idealized zero-branch/zero-memory-merge floor of `58.73–62.29 ms x1`**, strictly above the `53.83 ms x1` checked admission bar.
- Our measured safe-Rust E1 prototype (`spi-contract-e1` v2, exact on 24/24 TRAIN blocks matching W2's `spi--check` sample) prices at **`686.10 ms x1`** (`net 1.0×: -599.25 ms`, `checked 1.3×: -812.15 ms`), exposing the hidden random-access cost of `in_deg[v]`/`by[v]` tracking (`1.524 L2mr/r` during merge alone) and the `1→1` chain chase (`1.144 L2mr/r` before DFS even begins).

---

## 1. Checked Lean 4 Formalization (`lean/SpiFoundations.lean`)

Verified with `lean research/spi-foundations/lean/SpiFoundations.lean` (Lean 4 `v4.37.1`, exit 0, zero errors, zero warnings, zero `sorryAx`, zero external dependencies). Complements `LeanBwt.FirstReturn` (`research/lean-bwt/LeanBwt/FirstReturn.lean`) with an executable, stdlib-only reference implementation and SPI-specific proofs:

| Theorem | Statement | Axioms |
|---|---|---|
| `decodeByReturns_eq_walkLabels` | **Exact First-Return Decomposition:** for ANY map `f : α → α`, ANY label `lab : α → β`, and ANY subset `S : α → Bool` (empty, `{p}`, universal, separator class), concatenating return words equals byte-by-byte walking `f`. | `propext`, `Classical.choice`, `Quot.sound` |
| `qPrime_runs_le_three` | **`Q'` Piece Bound:** for ANY single-byte separator `c`, `L` restricted to `X_c = {L = c} ∪ {p}` has **≤ 3 maximal constant runs**. | `propext`, `Classical.choice`, `Quot.sound` |
| `lf_strict_mono_on_sep` | **`X_c` → `Y_c` Order Preservation:** for any stable `lf`, `lf` is strictly monotone on `X_c \ {p}` into the contiguous `F`-bucket `Y_c = {k : F[k] = c}`. | **none** |
| `lexLt_append_of_prefix_free` & `prefix_free_of_endsWithUniqueSep` | **Prefix-Free Word Ordering:** separator-terminated words with `sep` strictly at the final byte are prefix-free, so suffix order (`X_c`-rank order) preserves word order and every distinct word forms one contiguous interval. | `propext` (`Classical.choice`) |
| `cell_refinement_lower_bound` | **Partition-Refinement Lower Bound:** any cell assignment refining the `r` `ψ`-pieces has **`≥ r` distinct cells unconditionally** (symmetrically `E_fwd ≥ r`, `E_bwd ≥ max(r, N_frag)`). | `Classical.choice` |
| `distinct_L_distinct_T_of_perm` | **Input-Sensitivity (`Ω(r)` Reads):** flipping a single byte in any L-run changes `L`'s histogram, hence `T`, hence `(Ψ_X, Λ)`. No exact constructor can skip reading any L-run. | `propext`, `Classical.choice`, `Quot.sound` |

### Executable Generic Semantics & Adversarial Witnesses (12/12 passing)

The Lean executable `extractSpi` / `decodeSpi` imposes zero corpus assumptions and safely refuses invalid inputs (falling back to Open's route):

| Witness | Case | Result |
|---|---|---|
| 1 | `json_comma` (`{"a":1,"b":2,"a":1,"c":3}`, `,`) | `n=25 V=4 pieces=4 D=4 Q_runs=2 ok=true exact=true` |
| 2 | `prose_space` (non-JSON prose, wraparound at `p`) | `n=40 V=10 pieces=9 D=9 Q_runs=3 ok=true exact=true` |
| 3 | `absent_sep` (`banana`, `,`) | `n=6 V=1 pieces=1 D=1 Q_runs=1 ok=true exact=true` |
| 4 | `all_sep` (`,,,,,,`, `,`) | `ok=false reason=non_single_cycle` (6 self-loops; cyclic BWT without EOF sentinel is non-single-cycle) |
| 5 | `single_byte` (`[0x00]`, `,`) | `n=1 V=1 pieces=1 D=1 Q_runs=1 ok=true exact=true` |
| 6 | `binary_arb` (`[0x00, 0xFF, 0x2C, 0x80, ...]`) | `n=10 V=4 pieces=4 D=4 Q_runs=2 ok=true exact=true` |
| 7 | `wrap_p_check` (`ab,ab,c`, `,`) | `n=7 V=3 pieces=2 D=2 Q_runs=2 ok=true exact=true` |
| 8 | `g1_star_witness` (4 equal bytes + RLE1 count) | `hasFourEqualBytes = true` (caught by `G1*` guard) |
| 9 | `empty` (`[]`, `p=0`) | `refNone=true spiOk=false decNone=true reason=empty_block` |
| 10 | `p_oob` (`[a,b,c]`, `p=3`) | `refNone=true spiOk=false decNone=true reason=invalid_primary` |
| 11 | `periodic_multi_cycle` (`[b,b,a,a]`, `p=0`) | `refNone=true spiOk=false decNone=true reason=non_single_cycle` |
| 12 | `wrap_proper_prefix` (`ab,ab,a`, `,`) | `ok=true exact=true`; `"a"` (stopping at `p`) is a proper prefix of `"ab,"` — demonstrating the exact single-word wraparound caveat to `EndsWithUniqueSep` |

**Non-JSON real prose fixture (`tests/fixtures/induction-prose.txt`, `n=12,745`, `r=6,695`):**

| separator | `V` | `p_psi_X` | `Q_runs` | `D` | `Λ` (B) | doubling rounds | `sum(p_act)/r` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `' '` | 2,180 | 1,834 | **3** | 1,692 | 12,002 | 8 | 2.32 |
| `','` | 225 | 222 | **3** | 222 | 12,644 | 10 | 8.68 |
| `'.'` | 242 | 231 | **3** | 238 | 12,560 | 11 | 9.30 |
| `'z'` (rare) | 4 | 3 | **2** | 4 | 12,600 | 13 | 19.79 |
| `'\0'` (absent) | 1 | 1 | **1** | 1 | 3,395 | 13 | 21.71 |

Note: `Q_runs ≤ 3` holds universally for every single-byte separator (vs `466.38` for 2-byte `,:` on TRAIN).

---

## 2. Structural Invariants & Exact Event Lower Bounds (TRAIN `ord < 117`)

### 2.1 Exact Decomposition of `E_fwd - r` (8 TRAIN blocks: `0, 10, 20, 37, 50, 73, 90, 110`)

Witness: `scripts/census_structure.py` → `out/census_structure.json`.

| class | `p_ψ/r` | `mseg/r` | `p_psi_X/r` | `r_L_X/r` | `wc==D` | `E_fwd/r` | `nodes/r` | `+nx` | `+step` | `+pref` | `+orig` | `p_Q` |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|
| `,` | 1.0000 | 1.2241 | 0.0904 | 0.1014 | 8/8 | **1.9010** | 1.2036 | **0.0000** | **0.6039** | **0.2971** | **0.0000** | 2.50 |
| `:` | 1.0000 | 1.2241 | 0.1002 | 0.1097 | 8/8 | **2.3370** | 1.4766 | **0.0000** | **0.8070** | **0.5299** | **0.0000** | 2.75 |
| `,:` | 1.0000 | 1.2241 | 0.1138 | 0.1221 | 8/8 | **1.6718** | 1.0586 | **0.0000** | **0.4468** | **0.2250** | **0.0000** | 466.38 |
| `"` | 1.0000 | 1.2241 | 0.1183 | 0.1271 | 8/8 | **1.5597** | 1.0187 | **0.0000** | **0.3111** | **0.2486** | **0.0000** | 2.50 |

Findings:
1. **`p_ψ == r` exactly** on every block, and `mseg/r = 1.2241` exactly equals the slope-+1 piece count of `ψ²`.
2. **Exact excess decomposition:** `next_in_X` and `origin_contig` contribute **literally zero** extra splits (`0.0000 r`). For `sep = ','`, **100%** of `E_fwd - r = 0.9010 r` comes from `step` (**67%**, `0.6039 r`) and `prefix` (**33%**, `0.2971 r`).
3. **`p_psi_X` vs `p_psi_Y` boundary effect (exact diagnosis on `b090`):** `p_psi_X == p_psi_Y` on 7/8 blocks, differing by `12` on `b090` (`11,687` vs `11,699`). Cause: `L[p] = 34 ('"') ≠ ','`, `F[ψ[p]] = 101 ('e')`, `rank_X[p] = 30,242`, `rank_Y[ψ[p]] = 15,294`. That single non-separator row breaks order-preservation between `X`-rank and `Y`-rank (matching Theorem 3).
4. **`p_psi_X < r_L_X`:** raw slope-+1 pieces of `Ψ_X` (`0.0904 r`) are ~11% fewer than word-level BWT runs `r(L_X)` (`0.1014 r`), because adjacent `X`-ranks with distinct words can have contiguous images while still needing distinct `code` fields in the consumer.

### 2.2 Sufficient Statistics & the Singleton-Word Invariant (24-block W2 TRAIN sample: `0, 5, ..., 115`)

Witness: `scripts/check_bounds_24.py` → `out/bounds_24.json` (24/24 exact; reproduces W2 `spi--check`'s `dfs_ev_uncontr / r = 1.8294` to four decimal places).

- **Combinatorial sizes (mean per block):** `L_runs` = **94.9 KiB**, `Ψ_X` = **34.1 KiB** (L1-resident!), dictionary `Λ` = **154.4 KiB**.
- **Separability:** `Ψ_X` is a pure function of `(L, p, sep)` independent of word-ID deduplication or dictionary bytes; `rank_X` is a single sequential prefix sum over L-runs.
- **Singleton-word concentration (new invariant):**
  - **`D_rep / D = 0.1767`** (**82.3% of distinct words appear exactly once!**)
  - **`Lam_rep / Lam = 0.1780`** (**82.2% of `Λ` = `126.9 KiB/blk` is cold singleton words!**)
  - **`V_rep / V = 0.8999`**: the repeated core (`Lam_rep = 27.5 KiB/blk`, L1-resident!) covers **90.0% of ALL visits**.
- **Why `Λ` cannot be bypassed cheaply:** even without a trie, spelling the unique words writes `2.41 r` bytes (`154.4 KiB/blk`); prefix sharing (`nodes = 1.20 r`) cuts that by 2×, still `> r`.

### 2.3 Pigeonhole Bound on `1→1` Runs (New Theorem)

Because `mseg - r` equals both `Σ max(0, out_deg - 1)` and `Σ max(0, in_deg - 1)`, at least:
$$\frac{|\{i : \text{in\_deg}=1 \land \text{out\_deg}=1 \land i \notin X\}|}{r} \;\ge\; 1 - 2\left(\frac{\text{mseg}}{r} - 1\right) - \frac{r_X}{r}$$

On the 24-block W2 TRAIN sample (`mseg/r = 1.2169`, `r_X/r = 0.0055`):
- **Pigeonhole lower bound:** `0.5606`
- **Actual `is_11 / r`:** **`0.8846`** (`96.5%` thin `width ≤ 16`)
- **Actual `is_out1 / r`:** **`0.9022`**

---

## 3. Alternative Structural Reductions Evaluated (Distinct from W2)

### 3.1 Reduction A: Interval-Level `X`-Absorbing Doubling (`B_{k+1} = B_k ∘ B_k`)

Witness: `scripts/test_reductions.py` → `out/reductions.json`.

- **Mechanism:** Set `B_0(y) = y` if `y ∈ X`, else `ψ(y)`; square `B_{2d} = B_d ∘ B_d` until all rows absorb into `X`.
- **Measured (`b000`, `b037`, `b090`, `sep = ','`):** 10 rounds (`dist = 1..512`). `p_act` remains `≥ 1.0 r` through `dist = 16` (`44.2–46.9%` active rows). Total active pieces summed over rounds: **`6.89–7.31 r`** (`107–114 M` piece merges x1; `sum(p_tot) = 21.34–23.80 r`).
- **Verdict: STOP** (refuted). At even `1.0 ns/piece`, `107+ ms x1` alone exceeds both the `53.83 ms` checked and `77.05 ms` 1.0× budgets.

### 3.2 Reduction B: `1→1` Chain-Contracted SPI (`merge_packed` + 12-lane MLP `chase_11_packed` + contracted `dfs_11_packed`)

Witnesses: `scripts/contract_spi.py`, `scripts/check_bounds_24.py`, `rs/src/main.rs` (safe Rust, zero `unsafe`), `out/e1_v2_summary.json`.

- **Mechanism:** Contract all `88.46%` pure `1→1` non-`X` runs into macro-edges carrying their `1-byte-per-run` chain string (independent paths, zero branches, zero prefix logic). Run forward DFS strictly over the contracted graph (`0.1154 r` nodes = **7,677/blk**, `0.3323 r` edges = **22,110/blk**).
- **Exactness:** **24/24** TRAIN blocks bit-for-bit exact in both Python and safe Rust.
- **Structural cut achieved vs W2 `spi-forest-kernel` (`dfs2`):**
  - Graph nodes: **8.67× smaller** (`1.000 r → 0.1154 r`)
  - Graph edges: **3.66× smaller** (`1.217 r → 0.3323 r`)
  - DFS events: **2.53× fewer** (`1.8294 r → 0.7226 r`, `11.24 M` x1 vs `28.58 M`)
  - DFS L2 read misses per block-run: **1.26× fewer** (`0.720 → 0.574/r`)
- **Measured E1 (Valgrind Cachegrind, i9 geometry: I1/D1 32 KiB 8-way, L2 256 KiB 4-way, L3 2 MiB 16-way; 24 TRAIN blocks `0, 5, ..., 115`):**

| phase | unit | x1 M | Ir | Bcm | D1mr | L2mr | L3mr | L3mw | ns/unit | x1 ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `merge_packed` | run | 15.55 | 167.34 | 0.4722 | 1.8231 | 1.5244 | 0.3725 | 0.4601 | 13.764 | **214.01** |
| `chase_11_packed` | hop | 13.75 | 112.60 | 0.7008 | 1.7680 | 1.2934 | 0.3826 | 0.3093 | 11.427 | **157.18** |
| `dfs_11_packed` | event | 11.24 | 362.01 | 1.9869 | 1.5810 | 0.7938 | 0.1886 | 0.0518 | 27.463 | **308.56** |
| fixed W2 terms | — | — | — | — | — | — | — | — | — | **6.35** |
| **TOTAL (MLP-inc)** | — | — | — | — | — | — | — | — | — | **686.10** |

*Transparency note on prototype overhead:* `spi-contract-e1` v2 is un-tuned safe Rust (bounds checks, `extend_from_slice` dict copies, double `step_rec[nr]` check in chase, and random `in_deg[v]`/`by[v]` updates in merge). Its measured `686.10 ms x1` is therefore NOT the floor — however, it exposes two real structural costs omitted by ideal floors:
1. Random `in_deg[v]`/`by[v]` tracking inflates merge `L2mr` **8.2×** over W2's `merge3` (`0.185 → 1.524/r`).
2. `chase_11` adds **`1.144 L2mr/r` + `0.338 L3mr/r`** before DFS begins (total `L2mr/r = 3.242` vs W2 `0.905` and Open `0.59`).

### 3.3 Reduction C: `out_deg == 1` Core (`surv_nodes = 0.0978 r`, `dfs_ev = 0.5984 r`)

- Contracts `90.22%` of runs (including `in_deg > 1, out_deg == 1` pass-throughs via memoized jumps).
- **DFS events cut 3.06×** (`1.8294 r → 0.5984 r` = `9.30 M` x1).
- Still needs `14.03 M` x1 jump hops (`0.9022 r`) + merge + dictionary + fixed terms.

### 3.4 Reduction D: `deg-1` (`in_deg == 1 ∨ out_deg == 1`) State Elimination

- On `b000/b037/b090`: eliminates `93.2–93.9%` of nodes down to **`0.061–0.068 r` (`3,399–3,801` nodes/blk)** and **`0.280–0.295 r` edges**, using **`1.09–1.13 r` splices**.
- Random multigraph splicing (`≥ 1.10 r` random read/write edges) plus `deg1` tracking exceeds the merge floor before DFS begins.

---

## 4. Final Proof-and-Price Synthesis (vs Frozen 9.80 ms x1 Net Bar)

Frozen bar (`model/MODEL.md` s0): **`9.80 ms x1` net** (`3%` of `125.77 ms` wall / `0.385`). Removed shipped cost (W2 `spi-consumer` rule-4 basis): **`110.42 ms x1`**. Checked consumer (`spi-consumer` + `spi--check`, spelling B): **`23.57 ms x1`**. Maximum constructor budget: **`53.83 ms x1` (checked 1.3×)** / **`77.05 ms x1` (1.0×)**.

| body / bound | source | constructor ms x1 | consumer ms x1 | net 1.0× | net checked 1.3× | verdict |
|---|---|---:|---:|---:|---:|---|
| W1 SPI consumer ceiling | W1 (unchecked) | 0 (free) | ~49 | (+61.4) | — | ceiling only |
| W2 checked consumer ceiling | W2 `spi--check` | 0 (free) | 23.57 | +86.85 | **+79.78** | ceiling only |
| W2 B1 run-forest DFS (fk2 safe) | W2 `spi--check` | 393.16 | 23.57 | -306.31 | **-431.33** | STOP |
| W2 K-iii cell DFS | W2 `spi--check` | 552.80 | 23.57 | -465.95 | **-638.80** | STOP |
| `1→1` chain-contracted (measured v2 E1) | this work (E1) | 686.10 | 23.57 | -599.25 | **-812.15** | STOP |
| `1→1` chain-contracted (idealized fantasy floor)* | this work (LB) | **62.29** | 23.57 | +24.56 | **-1.20** | **STOP (< 9.80)** |
| `out_deg==1` core (idealized fantasy floor)* | this work (LB) | **58.73** | 23.57 | +28.12 | **+3.43** | **STOP (< 9.80)** |
| `X`-absorbing interval doubling (piece floor) | this work (E0) | ≥ 107.0 | 23.57 | ≤ -20.15 | **≤ -59.5** | STOP |

*\*Idealized fantasy floor = W2's 22-Ir zero-branch zero-memory merge floor (`17.51 ms`) + `1.10 ns/hop` 12-lane chase (`15.13` / `15.43 ms`) + `2.0 ns/ev` contracted DFS (`22.47` / `18.60 ms`) + fixed (`6.35 ms`) + cheapest guard (`0.83 ms`). Even when every phase simultaneously beats reality by 3–10×, neither reduction clears the `53.83 ms x1` checked admission bar (net `+3.43` / `-1.20` vs `9.80`).*

### Reopen Condition

SPI remains closed as a standalone native-lane constructor unless a genuinely different operation achieves **all-in constructor ≤ 53.83 ms x1 checked** (including front emission, merge/degree computation, exact word bytes, guards, and fallback) while keeping per-block working set + `0.88 MiB` output `≤ 2 MiB` L3 share. The single sharpest structural clue preserved for future work is the **82.2% singleton-word split** (`Lam_rep = 27.5 KiB/blk` covers `90.0%` of visits): any future hybrid that handles cold singletons directly without materializing a `154 KiB` dictionary or paying `≥ 1.0 r` random accesses to build `Ψ_X` escapes the constructor floor measured here.

---

## 5. Reproduction Commands

```bash
# 1. Lean 4 proofs + 12 executable witnesses (0 sorry, stdlib only)
lean research/spi-foundations/lean/SpiFoundations.lean

# 2. Structural census (8 TRAIN blocks: p_psi, mseg, E_fwd decomposition, p_Q, pk/r)
UC_DATA=/tmp/uc-work/data python3 research/spi-foundations/scripts/census_structure.py 0 10 20 37 50 73 90 110

# 3. Alternative reductions (X-absorbing doubling, chain/deg-1 contraction, singletons, prose)
UC_DATA=/tmp/uc-work/data python3 research/spi-foundations/scripts/test_reductions.py 0 37 90

# 4. Exact 1->1 contraction + 24-block W2 TRAIN sample (ord 0,5,...,115)
UC_DATA=/tmp/uc-work/data python3 research/spi-foundations/scripts/check_bounds_24.py

# 5. Safe-Rust E1 build + exactness check + Cachegrind (i9 geometry)
CARGO_TARGET_DIR=$PWD/research/spi-foundations/rs/target cargo build --release --manifest-path research/spi-foundations/rs/Cargo.toml
UC_DATA=/tmp/uc-work/data research/spi-foundations/rs/target/release/spi-contract-e1 0 37 73 90
```
