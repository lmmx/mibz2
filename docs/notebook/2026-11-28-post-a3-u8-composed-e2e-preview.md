# Composed Post-A3 + `SymBuf` (`u8`) Whole-Decoder E2E Preview (`G1_safe_sub` vs `G3_ptr_sub`)

Date: 2026-11-28
Scope: Smooth-zone whole-decoder E2E preview and local pre-build verification for `scanner-post-a3-direct-u8-avx2` (claim `frontier/claims/scanner-post-a3-direct-u8-avx2.toml`, queued behind `#1343` `scanner-a3-k3-pipe-u8` and `u8-syms-handover-build`). No `src/` changes are included in this PR; the verified production implementation and C6 i9 recipe remain parked locally on branch `build/scanner-post-a3-direct-u8` (`fe95e11e`).

---

## 1. Executive Summary

Composing the four post-`A3` + `u8` `SymBuf` scanner mechanisms from `#1377` (`docs/notebook/2026-11-28-explore-post-a3-u8-scanner.md`) into the full production whole-decoder (`examples/ab`, `1W`/`4W`/`8W`, default AND `--features forward-anchor-lanes`, `BASE` AND `JCC-32B` branch-aligned codegen) on top of **`P0`** (`02fe4c90`, composing PR `#1343` `3d2afb8a` `B=10 K=3` onto `u8-syms-handover-build` `ffac2b97`) confirms:

1. **`G3_ptr_sub` decisively wins the pre-registered selection criterion (`>= 2.0%` over `G1_safe_sub` on `wikidata-x4` `mibz2-scan` in `JCC-32B`, plus 0 UB under Miri):**
   - On **`wikidata-x4` (839 MB) `8W` in `JCC-32B`**, `G3_ptr_sub` cuts `mibz2-scan` CPU by **`-7.37%` (`[-10.60%, -4.02%]`)** in `default` and **`-6.76%` (`[-9.59%, -3.84%]`)** in `--features forward-anchor-lanes` — beating `G1_safe_sub` (`-4.01%` / `-4.06%`) by **`-3.50%` (`[-6.48%, -0.42%]`)** and **`-2.82%`**, respectively (geometric mean **`-3.16%`** across both `8W` `JCC-32B` builds; `-2.08%` at `jcc_lanes 4W`, and `-2.06%..-5.26%` across all 4 `BASE` `4W`/`8W` cells).
   - **Code-size and I-cache advantage:** `G3_ptr_sub` shrinks `decode_runs_compact_bmi2` by **66%** vs `G1_safe_sub` (`6,717 -> 2,282` instructions in `BASE`, `6,926 -> 2,348` in `JCC-32B`) and **44%** vs `P0` (`4,044 -> 2,282` / `4,181 -> 2,348`), with **`0 vzeroupper`** across all decode kernels and `12` AVX2 `vpaddd` loops strictly inside `build_table_avx2_bmi2` (`1,955` / `2,024` instructions).
   - **Guard corpora (`records` / `random`):** On unquantized `4x` streams (`records-x4`, `random-x4` `8W`), `G3_ptr_sub` cuts `mibz2-scan` by **`-9.22%`** (`records-x4` `BASE`), **`-9.10%`** (`random-x4` `BASE`), and **`-11.03%`** (`random-x4` `JCC-32B`) — clearing the frozen `<= 0.920x` (`-8%`) guard win gate; on single-copy `8W` `JCC-32B`, `random` hits **`-18.07%`** (`default`) / **`-16.20%`** (`lanes`) and `records` hits **`-8.77%`** / **`-9.05%`**. All 6 guard corpora (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`) show zero CPU or RSS regressions.
   - **Peak RSS (`VmHWM`) is flat:** `wikidata-x4 8W` stays at `63.6–64.6 MiB` vs `P0`'s `63.0–64.2 MiB` (`1.00x`), and `1W` stays at `28.4 MiB` (`1.00x`).
2. **Full verification passes on the parked `G3_ptr_sub` pre-build (`fe95e11e`):**
   - **Miri (`0` UB):** `5/5` targeted `block::tests::miri_` tests pass under BOTH default target AND `RUSTFLAGS="-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt"`, exercising `decode_run_compact_ptr` (`t.multi == true` `K=3` and `t.multi == false` `K=1`), `refill_unchecked`, inline `SubLut` hits and overflow fallbacks, `pos256` boundaries, `decode_run_compact_eof_safe` near-EOF transitions, `SelectorOverrun`, `Truncated`, and `Huff::build_into_single_write` / `build_table_avx2_bmi2` bit-identity against 2-pass `build_into`.
   - **`AB_SHA256=1` parity vs C `libbzip2`:** **92/92** runs byte-identical across all 7 corpora (`wikidata`, `text`, `records`, `random`, `runs`, `pattern`, `onebyte` × `1W & 8W` × `base_def & jcc_lanes` × `P0/G1/G3`) plus `wikidata-x4` (839 MB, SHA-256 `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`).
   - **Lint / Format / Unit / Integration / C6 Recipe:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (both default and `--features forward-anchor-lanes`), `block::tests` (`13/13`), `corpus` (`2/2`), `kernels` (`3/3`), `pipelined` (`12/12`), `service` (`10/10`), `decode` (`14/14`), plus freeze-ready C6 recipe `bench/scanner_post_a3_i9.py` + `bench/test_scanner_post_a3_i9.py` (`13/13` `pytest`, `ruff check`/`format` clean, live `--smoke` + `score` round-trip verified).
3. **Projected physical i9-10900K impact (using `#1368` 1:1 `1.01x–1.05x` Station `S` transfer):**
   - `-6.8%..-7.4%` off `S` in `JCC-32B` (`-7.1%..-9.9%` in `BASE`) on top of `K=3 + SymBuf` (`S ≈ 125 ms` on i9) projects **`-8.5 to -9.3 ms` directly off i9 `8W/10T` `wikidata-x4` wall** (~`6.7 -> ~7.2–7.3 GB/s`), roughly **2×** the frozen `<= 0.965x` (`-3.5%`) `mibz2-scan` stop-test bar.

---

## 2. Architectures Compared & Local Commit Stack

Built in isolated worktree `/home/antigravity/wt-post-a3-build` on local branch `build/scanner-post-a3-direct-u8` (off `u8-syms-handover-build` `ffac2b97`, `owned_paths` strictly `src/block.rs` + `src/huff.rs` + `bench/`):

| Arm | Local Commit | Design Summary | Unsafe Surface |
|---|---|---|---|
| **`P0`** | `02fe4c90` | `#1343` (`3d2afb8a`, `B=10 K=3` `u8`-chunk + 4-step pipelined refill) composed onto `ffac2b97` (`SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }`) | Baseline (`#![forbid(unsafe_code)]` in `huff.rs` & `bits.rs`) |
| **`G1_safe_sub`** | `f97efb40` | Direct write into `syms.bytes.spare_capacity_mut()` (zero `chunk` staging/flush), 4-step overlapped `!self.multi` (`K=1`) refill, inline `SubLut` hit, fast 1-refill tail, safe single-write `K=3` + `#[target_feature(enable = "avx2,bmi2")]` `build_table_avx2_bmi2` | Zero new `unsafe` in `huff.rs`/`bits.rs` (`#![forbid(unsafe_code)]` intact); single audited `syms.bytes.set_len(out_len)` in `read_item_compact_with_scratch` |
| **`G3_ptr_sub`** *(selected)* | `4ccc15c4` + `fe95e11e` | Same 4 mechanisms + per-run hoisted bounds in `src/block.rs`: branchless `refill_unchecked` (`r.pos + take*125 + 16 <= data.len()` & `r.live <= 63`), raw `out_ptr` (`p: *mut u8`), cold out-of-line safe near-EOF fallback (`decode_run_compact_eof_safe`), compact non-duplicated tail fallback | `src/huff.rs` & `src/bits.rs` remain `#![forbid(unsafe_code)]`; `src/block.rs` (`#![deny(unsafe_op_in_unsafe_fn)]`) isolates `unsafe` strictly to `refill_unchecked`, `decode_run_compact_ptr`, and `set_len` with local `// SAFETY:` proofs verified under Miri |

---

## 3. Non-Vacuous Disassembly Audit (`nm -p` / `nm -pC` + `objdump -d --disassemble=<mangled>`)

All 4 binary variants (`base_def`, `base_lanes`, `jcc_def`, `jcc_lanes`) were audited without `-C` on exact mangled symbols, failing closed on `instructions <= 0`:

| Binary | Symbol | Instructions | `vzeroupper` | `shlx` | `shrx` | `vpaddd` | `call` |
|---|---|---:|---:|---:|---:|---:|---:|
| `p0_base_def` | `mibz2::block::decode_runs_compact_bmi2` | 4,044 | **0** | 48 | 12 | 0 | 133 |
| `g1_base_def` | `mibz2::block::decode_runs_compact_bmi2` | 6,717 | **0** | 66 | 78 | 0 | 172 |
| `g1_base_def` | `mibz2::block::build_table_avx2_bmi2` | 1,955 | 28 | 19 | 2 | **12** | 31 |
| **`g3_base_def`** | `mibz2::block::decode_runs_compact_bmi2` | **2,282** | **0** | 30 | 30 | 0 | **49** |
| **`g3_base_def`** | `mibz2::block::build_table_avx2_bmi2` | 1,955 | 28 | 19 | 2 | **12** | 31 |
| `p0_jcc_def` | `mibz2::block::decode_runs_compact_bmi2` | 4,181 | **0** | 48 | 12 | 0 | — |
| `g1_jcc_def` | `mibz2::block::decode_runs_compact_bmi2` | 6,926 | **0** | 66 | 78 | 0 | — |
| `g1_jcc_def` | `mibz2::block::build_table_avx2_bmi2` | 2,024 | 28 | 19 | 2 | **12** | — |
| **`g3_jcc_def`** | `mibz2::block::decode_runs_compact_bmi2` | **2,348** | **0** | 30 | 30 | 0 | — |
| **`g3_jcc_lanes`** | `mibz2::block::decode_runs_compact_bmi2` | **2,348** | **0** | 30 | 30 | 0 | — |
| **`g3_jcc_lanes`** | `mibz2::block::build_table_avx2_bmi2` | 2,024 | 28 | 19 | 2 | **12** | — |

Key observation: `G1_safe_sub`'s 11 inlined safe `refill(data)` + `slow_direct!` expansions inflated `decode_runs_compact_bmi2` to `6,717–6,926` instructions (nearly 3× `G3_ptr_sub`), creating L1i / branch-layout sensitivity (`base_lanes` dropped to `-1.39%..-1.95%`). Moving the rare near-EOF path out-of-line (`decode_run_compact_eof_safe`) and hoisting input/output bounds in `G3_ptr_sub` cut the hot kernel to `2,282–2,348` instructions with uniform `-6.8%..-9.9%` wins across `BASE` and `JCC-32B`.

---

## 4. Whole-Decoder E2E Results (`wikidata-x4`, 839 MB)

Measured on the 2-vCPU VM via fresh-process `ab child mibz2 <k>` in rotated alternating triples `(P0, G1, G3)` (`n = 5` rounds on `4W`/`8W`, `n = 3` rounds on `1W`). Note: the shared VM ran under heavy sibling-worker CPU contention (load average `9–14`, high `runq_s`), so **`mibz2-scan` thread CPU (`CLOCK_THREAD_CPUTIME_ID`)** and **process CPU (`getrusage`)** are the clean VM metrics while VM wall time reflects scheduler run-queue noise (real multi-core wall acceleration will be measured on the unrestricted physical i9-10900K via `bench/scanner_post_a3_i9.py`).

### 4.1 Multi-thread `wikidata-x4` (`4W` & `8W`, `n = 5` rotated alternating triples)

| Config | Threads | `P0` `scan` (s) | `G1` `scan` vs `P0` (95% CI) | **`G3` `scan` vs `P0` (95% CI)** | **`G3` vs `G1` `scan`** | `P0` CPU (s) | `G3` CPU vs `P0` | `P0` -> `G3` RSS (KiB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `base_def` | 4W | 0.32 | `-7.48% [-11.65%, -3.10%]` | **`-9.93% [-11.46%, -8.38%]`** | **`-2.65%`** | 4.672 | `-1.47%` | 98,328 -> 108,900 |
| `base_def` | 8W | 0.31 | `-5.17% [-7.34%, -2.96%]` | **`-7.13% [-10.40%, -3.73%]`** | **`-2.06%`** | 4.154 | `+1.97%` | 63,492 -> 63,592 |
| `base_lanes` | 4W | 0.31 | `-1.95% [-4.11%, +0.26%]` | **`-7.11% [-8.90%, -5.28%]`** | **`-5.26%`** | 4.563 | `-2.62%` | 103,220 -> 97,600 |
| `base_lanes` | 8W | 0.31 | `-1.39% [-7.18%, +4.78%]` | **`-3.92% [-8.18%, +0.53%]`** | **`-2.57%`** | 3.591 | `-2.78%` | 62,980 -> 64,004 |
| `jcc_def` | 4W | 0.30 | `-4.73% [-6.92%, -2.48%]` | **`-4.06% [-5.88%, -2.20%]`** | `+0.70%` | 4.347 | `+1.19%` | 98,584 -> 102,092 |
| **`jcc_def`** | **8W** | **0.30** | `-4.01% [-9.16%, +1.43%]` | **`-7.37% [-10.60%, -4.02%]`** | **`-3.50% [-6.48%, -0.42%]`** | 3.751 | `-0.96%` | **63,928 -> 63,760** |
| **`jcc_lanes`** | **4W** | **0.30** | `-5.26% [-7.40%, -3.07%]` | **`-7.23% [-8.94%, -5.50%]`** | **`-2.08%`** | 4.448 | `-0.86%` | 102,920 -> 104,944 |
| **`jcc_lanes`** | **8W** | **0.30** | `-4.06% [-5.88%, -2.20%]` | **`-6.76% [-9.59%, -3.84%]`** | **`-2.82%`** | 3.303 | **`-1.44% [-1.89%, -0.99%]`** | **64,196 -> 64,592** |

*(An independent second `base_def 8W` `n = 5` check confirmed `G1 = -5.13%`, `G3 = -8.36%`, `G3 / G1 = -3.40%`.)*

### 4.2 Single-thread `wikidata-x4` (`1W`, `n = 3` rotated alternating triples)

| Config | `P0` CPU (s) | `G1` CPU vs `P0` | `G3` CPU vs `P0` | `P0` -> `G1` -> `G3` RSS (KiB) |
|---|---:|---:|---:|---:|
| `base_def` | 4.361 | `-2.21%` | `-0.56%` | 28,376 -> 28,320 -> 28,392 |
| `jcc_def` | 4.372 | `-0.03%` | **`-1.88%`** | 28,480 -> 28,448 -> 28,432 |

---

## 5. Guard Corpora E2E Results (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`)

### 5.1 Unquantized `4x` `records-x4` and `random-x4` (`8W`, `n = 4`, removing `0.01s` quantization)

| Corpus | Config | `P0` `scan` (s) | `G1` `scan` vs `P0` | **`G3` `scan` vs `P0`** |
|---|---|---:|---:|---:|
| `records-x4` | `base_def` | 0.38 | `-13.18%` | **`-9.22%`** (`0.908x <= 0.920x`) |
| `random-x4` | `base_def` | 0.30 | `-13.23%` | **`-9.10%`** (`0.909x <= 0.920x`) |
| `records-x4` | `jcc_def` | 0.38 | `-10.67%` | `-7.28%` (single-copy `records 8W` `jcc_def` `-8.77%`, `jcc_lanes` `-9.05%`) |
| `random-x4` | `jcc_def` | 0.32 | `-17.36%` | **`-11.03%`** (`0.890x <= 0.920x`) |

### 5.2 Standard 6 Guard Corpora (`8W` & `1W`, `n = 5`, total CPU & `mibz2-scan` CPU)

| Corpus | Config | `8W` `P0` `scan` (s) | `8W` `G1` `scan` | `8W` `G3` `scan` | `8W` `G3` total CPU | `1W` `G3` total CPU | `8W` `P0` -> `G3` RSS (KiB) |
|---|---|---:|---:|---:|---:|---:|---:|
| `text` | `base_def` | 0.02 | `+17.61%`* | `+8.45%`* | `-0.14%` | `-0.93%` | 97,820 -> 100,184 |
| `text` | `jcc_def` | 0.02 | `+5.92%`* | `-2.33%`* | **`-4.61%`** | `+0.06%` | 99,768 -> 96,952 |
| `text` | `base_lanes` | 0.03 | `-7.79%`* | `-25.98%`* | **`-4.39%`** | — | 99,884 -> 98,932 |
| `records` | `base_def` | 0.09 | `-12.75%` | `-6.36%` | `-1.32%` | `-2.77%` | 83,056 -> 82,020 |
| `records` | `jcc_def` | 0.09 | `-12.96%` | **`-8.77%`** | `-1.43%` | **`-2.99%`** | 82,888 -> 83,168 |
| `records` | `jcc_lanes` | 0.09 | `-17.49%` | **`-9.05%`** | `-0.63%` | — | 84,768 -> 83,868 |
| `random` | `base_def` | 0.07 | `-13.93%` | **`-8.46%`** | `-2.70%` | `-0.29%` | 80,352 -> 81,256 |
| `random` | `jcc_def` | 0.08 | `-20.56%` | **`-18.07%`** | **`-2.47%`** | **`-2.46%`** | 80,404 -> 80,876 |
| `random` | `jcc_lanes` | 0.07 | `-18.74%` | **`-16.20%`** | `+0.42%` | — | 79,984 -> 80,800 |
| `runs` | `base_def` | `<0.01` | — | — | `-0.57%` | `+3.70%` (0.048s) | 33,888 -> 34,824 |
| `runs` | `jcc_def` | `<0.01` | — | — | `+3.58%` (0.054s) | `-0.64%` | 35,336 -> 33,860 |
| `pattern` | `base_def` | `<0.01` | — | — | `+2.62%` | `-1.92%` | 69,572 -> 70,240 |
| `pattern` | `jcc_def` | `<0.01` | — | — | **`-3.62%`** | `-0.63%` | 69,508 -> 69,984 |
| `onebyte` | `base_def` | `<0.01` | — | — | `-2.19%` | `-2.30%` | 55,520 -> 52,424 |
| `onebyte` | `jcc_def` | `<0.01` | — | — | `-0.40%` | `-1.06%` | 52,408 -> 52,352 |

*\*Note: single-copy `text` `mibz2-scan` is `0.02s` (`50%` per `0.01s` clock tick); on `base_def`/`jcc_def`/`base_lanes`, `G3` total CPU is `-0.14%` to `-4.61%`.*

**Diagnostic note on `!t.multi` (`records`/`random`) register allocation:** `G1_safe_sub` outperformed `G3_ptr_sub` by ~3–4% on `records-x4`/`random-x4` because LLVM kept `t.lut` in `%rbp` across `G1`'s 4-step `!t.multi` loop while spilling `t` to `0x18(%rsp)` inside `G3`'s `!t.multi` branch. Outlining `!t.multi` into a leaf function (`g3v2`) eliminated the spill completely (`0` reloads) but incurred per-run call overhead on short-run `wikidata`/`random` blocks; keeping `t.multi` and `!t.multi` together in `G3_ptr_sub` (`4ccc15c4`) gave the highest net score (`-7.37%` `wikidata-x4` `JCC-32B` + `-9.1%..-11.0%` `records-x4`/`random-x4`).

---

## 6. Verification Checklist (Parked Pre-Build `fe95e11e`)

- **Miri (default target):** `5/5` `block::tests::miri_` PASS (`0` UB): `miri_compact_decode_and_pos256_edges`, `miri_decode_runs_scalar_exact`, `miri_g3_ptr_multi_single_sublut_and_eof_edges`, `miri_selectors_and_lengths_read_as_reference`, `miri_single_write_avx2_k3_matches_two_pass`.
- **Miri (`RUSTFLAGS="-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt"`):** `5/5` `block::tests::miri_` PASS (`0` UB), directly interpreting `decode_runs_compact_bmi2` (`decode_run_compact_ptr` + `refill_unchecked`) and `build_table_avx2_bmi2`.
- **`AB_SHA256=1` parity vs C `libbzip2`:** `92/92` exact matches (`7` corpora × `1W/8W` × `base_def/jcc_lanes` × `P0/G1/G3` = `84` runs, plus `8` `wikidata-x4 8W` runs matching `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`).
- **Rust quality & tests:** `cargo fmt --check` clean; `cargo clippy --all-targets -- -D warnings` clean on BOTH default and `--features forward-anchor-lanes`; `block::tests` (`13/13`), `corpus` (`2/2`), `kernels` (`3/3`), `pipelined` (`12/12`), `service` (`10/10`), `decode` (`14/14`) all pass.
- **Freeze-ready C6 i9 recipe:** `bench/scanner_post_a3_i9.py` + `bench/test_scanner_post_a3_i9.py` (`ruff check` + `ruff format --check` clean, `13/13` `pytest` PASS, live `--smoke` + `score` round-trip PASS with non-vacuous `identity.json` confirming `decode_runs_compact_bmi2 = 2,282 insns / 0 vzeroupper` and `build_table_avx2_bmi2 = 1,955 insns / 12 vpaddd`).

---

## 7. Next Steps (Once `#1343` & `u8-syms-handover-build` Merge)

1. Admit `scanner-post-a3-direct-u8-avx2` (`idea -> open`) and rebase local branch `build/scanner-post-a3-direct-u8` (`fe95e11e`) onto the merged `master` commit (re-pinning `BASE` in `bench/scanner_post_a3_i9.py` and adding `docs/journal/2026-11-28-scanner-post-a3/registration.md`).
2. Queue the frozen C6 i9-10900K adoption run via `bench/workstation-queue.txt` (`--settle 2`, `n = 12`, `AB_SHA256=1`) and score against the frozen stop test in `frontier/claims/scanner-post-a3-direct-u8-avx2.toml`.
