# Move-Pointer Band-Native Contraction via Zero-Sort Run-Space Squaring (`v1`–`v3`)

- **Investigation:** `decoder-composition--move-pointer-band-squaring`
- **Mechanism:** `runspace-band-squaring-move-pointer`
- **Base commit (`origin/master`):** `2f59b48b0020f68502809790d4c103fb0528069e`
- **Frozen pre-data registration:** `ca5b08202a4f0a6eee76e1dbe814c7a9c138150f` ([`registration.md`](registration.md), SHA-256 `72e9734a6b16629e4a39d03a12797e077d16f9b2413c686233133991e49bc9f8`)
- **Mathematical proofs:** [`PROOFS.md`](PROOFS.md) (Theorems 1–4)
- **Implementation:** `#![forbid(unsafe_code)]`, zero external crates beyond `mibz2` (`features = ["moonshot"]` for read-only `Runs::records()`), `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` `4/4 PASS` (zero root `src/` or `Cargo.*` edits).

## 1. Strict C2 Dispositions

- **Rule 0 (Exactness — mandatory): PASS (`0` failures).**
  - Exhaustive finite verifiers (`cargo test --release`, `0.45 s`): all `510` binary $L$ ($n=1..8$, `3,586` `(L, orig_ptr)` pairs), all `363` ternary $L$ ($n=1..5$), `1,000` seeded random multi-cycle/periodic/fixed-point $L$ ($n \in [1, 256]$), plus large `4,096..16,385` heavy-tailed multi-lane $\gcd(n, 16)$ checks across `v1`, `v2`, `v3`, $d$-balancing, and Theorem 4 adaptive depth (`0` failures).
  - Real corpora & synthetic guards: `117/117` train Wikidata Open blocks × `v1` (`13` arms) + `v2` (`12` arms) + `v3` (`12` arms), `116/116` held-out Wikidata Open blocks × `9` confirmation arms, `34/34` dense blocks (`docs_md`, `src_rs`, `repo_json`), and `24/24` synthetic guard blocks (`random`, `runs`, `periodic`) — `0` byte mismatches against `mibz2::bwt::walk`.
- **Rule A (Direct move-pointer `E` vs shift-6 directory `ctrl_shift_dir_k8` on `116` held-out Wikidata Open blocks, bar `<= 0.50x` in `4/4` `{baseline, native} x {WARM, COLD_64M}`): PARTIAL / STRICT FAIL (budget-bounded on `native`; matched `k=8` reaches `0.633x–0.634x` on `baseline`, `k=16` reaches `0.453x–0.458x`).**
  - *Discovery — heavy-tailed BWT run-chase obstruction:* Unbalanced direct move pointers (`v2_k8_unbal_1l`, `226.72 MiB`) are **SLOWER** than shift-6 binary search (`894.47` vs `768.29 ms` WARM = **`1.164x`**, `889.98` vs `767.53 ms` COLD = **`1.160x`**, `2/2 VALID`, zero-overlap `SLOW`), because Wikidata's heavy-tailed BWT runs map across thousands of narrow bands, causing `mean = 29.07` (`max = 4,248`) linear chase iterations per move step (`stage0_census.tsv`).
  - *Mechanism confirmed — Nishimoto–Tabei `d=2` balancing + deferred 1-miss/step resolution (`v3`):* Exact iterative `d=2` balancing (`<= 2` extra steps guaranteed, `+26.3%` bands: `226.7 -> 286.4 MiB`) plus 4-lane deferred 1-miss/step walk (`v3_k8_d2_4l`) cuts `E` **`1.84x` vs unbalanced** (`894.5 -> 486.8 ms`) and beats `ctrl_shift_dir_k8` **`1.58x`** (`0.634x` WARM `486.76` vs `768.29 ms`, `0.633x` COLD `486.08` vs `767.53 ms`, `2/2 VALID`, `ctrl_spread = 1.029–1.030`, zero-overlap `FAST`), short of the frozen `<= 0.50x` (`>= 2.0x`) bar at `k = 8`. At `k = 16`, `v3_k16_d2_4l` (`796.48 MiB`) crosses the `<= 0.50x` bar at **`0.458x` WARM (`351.91 ms`, `2.18x` faster)** and **`0.453x` COLD (`347.94 ms`, `2.21x` faster)** (`2/2 VALID`, zero-overlap `FAST`), yet remains `1.27x–1.31x` slower than shipped `ctrl_mibz2_open_runs`'s **entire paid `C+E`** (`269.10` / `274.24 ms`).
  - *Budget honesty:* `native` and `jcc32` `confirm_e` runs hit the 10-minute command timeout under heavy 2-vCPU shared-devbox contention at the 90-minute effort cap (`17:02Z`) and are reported as incomplete rather than extrapolated.
- **Rule B (Paid `C+E` vs shipped `ctrl_mibz2_open_runs`, bar `<= 0.95x`): SCOPED OBSTRUCTION (DECISIVE FAIL).**
  - On `117` train Wikidata Open blocks (`dev_v1_diag.tsv`, `dev2_v2_diag.tsv`, `dev3_v3_diag.tsv`), shipped `ctrl_mibz2_open_runs` completes **both** construction and 4-lane emission in **`235.7–311.5 ms`** (`~2.2–3.0 ns/byte` total).
  - Even with zero comparison sorts (Theorem 1), AoS-16B packed bands, zero per-block heap allocations, and zero-split `STOP_BIT` guard tagging (`v2_k8_unbal_1l`), constructing $B_1 \to B_2 \to B_4 \to B_8$ alone takes **`1,553.6–2,566.4 ms`** (`6.6x–8.2x` slower than `OpenCells`'s entire `C+E`), rising to **`3,486.3 ms`** with 2-round `d=4` balancing (`v3_k8_d4r2_4l`, `13.0x` slower paid `C+E`) and **`6,912–7,127 ms`** with 16-round exact `d=2` balancing (`v2_k8_d2_4l`, `31.8x` slower).
  - **Root cause (structural lower bound):** Each run-space squaring pass $B_m \to B_{2m}$ must permute $M_{2m}$ bands twice across the BWT permutation $\pi$ (once into source order, once into image order). For `k=8` on Wikidata, $M_2 + M_4 + M_8 = 35.7\text{ M}$ pieces (~`107 M` L3-missing random touches across `1.5–3.0 MiB`/block), giving an inherent `~35–45 ns/piece` (`~1.5 s` per `105 MB`) scatter floor — an order of magnitude above `OpenCells`'s unbranched Rauzy-path contraction (`1.8 M` nodes).
- **Rule C (Dense corpora & synthetic guards): EXACT (`58/58` blocks, `0` mismatches); SCOPED OBSTRUCTION ON PAID COST (`43x–85x` slower than `Segmented` on dense, `3.8x–58.6x` on guards).**
  - `confirm_dense_base_n1.tsv` (`n=1` baseline WARM): on dense corpora (`r_1/n = 0.28–0.37`), `B_8` approaches `0.62–0.83 n` bands (`m8/r1 = 2.21–2.67`), so `v3_k8_d4r2_4l` paid `C+E` runs `4,990.7` vs `58.4 ms` (`85.5x` `docs_md`), `3,093.4` vs `43.6 ms` (`71.0x` `src_rs`), and `2,747.3` vs `63.5 ms` (`43.3x` `repo_json`), confirming run-space squaring is strictly confined to low-`r/n` regimes and requires an O(1) run-ratio fallback gate to `Segmented` on dense inputs.

## 2. Stage 0 Structural Census (`data/stage0_census.tsv`)

| Corpus | Blocks | `total_n` | `r1` (`r1/n`) | `m8` (`m8/r1`) | `m16` (`m16/r1`) | `m32` (`m32/r1`) | `k8` mean / max extra | `k8 d4` 1-pass `m` / mean / max | `adapt(8,16)` `t=4` `m` / long-row % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata_train` | 117 | 105.30 M | 7.63 M (0.0725) | 14.97 M (1.961x) | 20.57 M (2.695x) | 29.11 M (3.813x) | **29.10** / 2,611 | 16.19 M / 4.31 / 347 | 20.30 M / 85.68% |
| `wikidata_heldout` | 116 | 104.40 M | 7.51 M (0.0719) | 14.86 M (1.979x) | 20.46 M (2.725x) | 29.11 M (3.877x) | **29.07** / 4,248 | 16.07 M / 3.96 / 1,044 | 20.21 M / 85.72% |
| `docs_md` | 13 | 11.47 M | 4.26 M (0.3716) | 9.53 M (2.236x) | 10.29 M (2.415x) | 10.82 M (2.540x) | 3.89 / 1,594 | 9.61 M / 0.41 / 228 | 9.96 M / 12.55% |
| `src_rs` | 10 | 8.17 M | 2.36 M (0.2890) | 6.31 M (2.672x) | 7.11 M (3.008x) | 7.59 M (3.212x) | 0.41 / 349 | 6.36 M / 0.18 / 19 | 6.71 M / 13.03% |
| `repo_json` | 11 | 9.46 M | 2.65 M (0.2806) | 5.88 M (2.214x) | 6.84 M (2.577x) | 7.65 M (2.882x) | 2.50 / 327 | 6.02 M / 0.45 / 52 | 6.61 M / 32.55% |

## 3. Stage 2 Held-Out Consumer Confirmation (`data/confirm_e_base.tsv`, `116` Held-Out Wikidata Open Blocks, `n = 7` Interleaved, Baseline x86-64, `2/2 VALID`)

| Arm | Total Map (MiB) | WARM `E` med ms (`[min..max]`) | WARM vs `shift_dir` (`zo`) | COLD_64M `E` med ms (`[min..max]`) | COLD vs `shift_dir` (`zo`) |
|---|---:|---:|---:|---:|---:|
| `ctrl_shift_dir_k8` | 232.94 | 768.29 `[756.76..778.84]` | 1.000x (`CTRL`, spread 1.029) | 767.53 `[752.87..775.56]` | 1.000x (`CTRL`, spread 1.030) |
| `v2_k8_unbal_1l` | 226.72 | 894.47 `[879.61..937.76]` | **1.164x** (`SLOW`) | 889.98 `[881.88..916.02]` | **1.160x** (`SLOW`) |
| `v3_k8_d2_1l` | 286.44 | 600.20 `[571.59..607.88]` | 0.781x (`FAST`) | 586.71 `[574.83..615.13]` | 0.764x (`FAST`) |
| `v3_k8_d2_4l` | 286.44 | **486.76** `[483.76..491.30]` | **0.634x** (`FAST`) | **486.08** `[474.56..602.61]` | **0.633x** (`FAST`) |
| `v3_k8_d2_8l` | 286.44 | 508.03 `[495.43..526.70]` | 0.661x (`FAST`) | 510.12 `[501.64..689.15]` | 0.665x (`FAST`) |
| `v3_k16_d2_1l` | 796.48 | 562.42 `[554.25..582.72]` | 0.732x (`FAST`) | 562.87 `[555.51..660.72]` | 0.733x (`FAST`) |
| `v3_k16_d2_4l` | 796.48 | **351.91** `[342.82..360.87]` | **0.458x** (`FAST`) | **347.94** `[344.47..385.79]` | **0.453x** (`FAST`) |
| `v3_k16_d2_8l` | 796.48 | 373.80 `[367.70..377.84]` | 0.487x (`FAST`) | 367.66 `[365.07..376.87]` | 0.479x (`FAST`) |
| `ctrl_mibz2_open_ce_ref` (full `C+E`) | — | **269.10** `[266.42..283.64]` | 0.350x (`FAST`) | **274.24** `[271.44..292.83]` | 0.357x (`FAST`) |

## 4. Reusable Condensed Capabilities & Next Distinct Direction

1. **Reusable exact Rust operations (`src/lib.rs`, `src/v2.rs`, `#![forbid(unsafe_code)]`):**
   - Zero-sort $O(M)$ dual-order run-space interval squaring (`square_aos64`, `square_aos128`) directly from `mibz2::runs::Runs::records()`.
   - Iterative fixed-point Nishimoto–Tabei `d=2` balancing (`balance_aos64_capped`, `balance_aos128_capped`) guaranteeing `<= 2` chase steps.
   - Zero-split `STOP_BIT` predecessor-guarded multi-lane stitching (`build_guards`, `FastMoveMap8/16::build_zero_split`, `consume_v3_*`) exact for arbitrary finite bijections including multi-cycle/periodic $L$ and arbitrary $\gcd(n, k)$.
   - Width-gated adaptive squaring (`MoveMap16::build_adaptive_from_u64`, Theorem 4).
2. **Next distinct direction (escaping both obstructions):** Do **not** build fixed-depth band tables by repeated run-space squaring (its $\Omega(M)$ double-permutation scatter per doubling level exceeds `OpenCells`'s entire `C+E`), and do **not** use unbalanced move pointers on heavy-tailed BWT runs (`mean = 29.1` chase steps). Any band-native challenger competing with `OpenCells` must either (a) contract variable-length unbranched Rauzy paths directly in $O(r_1)$ without $M_{2^j}$ squaring passes (like `OpenCells` with longer multi-branch selective shortcuts), or (b) target a **different** critical-path bottleneck (e.g. parallelising or slashing the 140 ms serial Huffman scanner `S`).
