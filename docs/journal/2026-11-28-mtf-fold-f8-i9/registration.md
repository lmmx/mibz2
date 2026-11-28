# C6 Adoption Registration: composed `mtf-fold` (`d321fef8`) + `F8` (`4fe4f865`) + `bitmap_prescan_bmi2` (`bench-mtf-fold-i9`)

- **Claims:** `frontier/claims/mtf-fold-streaming-admission.toml` + `frontier/claims/fold-a5a6a-fast-pass1-pass2.toml` (P2, `build`, `striated`)
- **Kind:** C6 physical i9-10900K adoption registration (`docs/team/PERFORMANCE-POLICY.md`; requires one independent review by a different agent before queueing on the workstation). C2 applies: no threshold or verdict rule is relaxed after hardware data is seen.
- **Recipe:** `just submit bench-mtf-fold-i9` (`.just/mtf-fold-i9.just` -> `bench/mtf_fold_i9.py`)

---

## 1. Mechanism and scope

Compose the four verified mechanisms behind `--features mtf-fold` against the shipped decoder (`src/runs/fold.rs`, `src/open/outq.rs` [`#![forbid(unsafe_code)]`], `src/open.rs`, `src/runs.rs`, `src/bwt.rs`, `src/lib.rs`, `src/parallel.rs`):

1. **Streaming guard & single-buffer pooling (`d321fef8`):**
   - Align `runs::fold::refused()` to `OpenCells`'s `0.21` dense ceiling (`ceil(21 * max_len / 100)`).
   - Pre-screen dense-band (`lits >= ceil(max_len / 10)`) and sparse/sub-bound (`lits * 64 < max_len || end * 14 < max_len`) injective blocks over Pass 1's `(lit, one)` bitmaps *before* acquiring an output buffer or entering Pass 2, with zero-rebuild bitmap reuse (`runs::front_with_bitmaps`) and `invert_runs_not_open` on `Outcome::NotOpen`.
   - Borrow a single recycled output buffer lazily from `free_out` (`decode_owned_pooled`) and return `b.syms` on admission, eliminating the `+4.2..+5.0 MiB` 8W dual-buffer RSS stacking.
2. **64-symbol `u64 vptest` Pass 1 (`4fe4f865`, `#1274` port):**
   - Build `(lit, one)` 64 symbols/iter using `_mm256_subs_epu16(x, eob - 1)` so a single `vptest` proves both no-EOB and `s < b.eob`, writing only 2 trailing zero `u64` words (`1` `vzeroupper`, `0` YMM spills).
3. **Hoisted `Slot8` `OutQ16` + `NO_MARK` batching (`4fe4f865`, `#![forbid(unsafe_code)]`):**
   - Return `(cnt, batch_rows)` from `fill_batch_avx2` (`0` `vzeroupper`, `0` `ymm`).
   - Split-borrow `out: &mut [u8]` and packed 8-byte `Slot8 { cur, end }` from cold `FoldMeta`, hoist both `NO_EPOCH` and `NO_MARK` once per 512-run batch, inline the fast thick-strip write with cold `grow_edges_vec`, keep `FoldMeta::push_slow` 4-rank unrolled (`0` `vzeroupper`, `0` `ymm`), and preserve `buf.len()` when `buf.len() >= bound + INLINE`.
4. **BMI1/BMI2/LZCNT bitmap prescan (`bitmap_prescan_bmi2`):**
   - Runtime-gated (`runs::front_fast(k)`) `#[target_feature(enable = "bmi1,bmi2,lzcnt")]` prescan with inner `while w != 0` and `_bzhi_u64` (`0` `vzeroupper`, `0` `ymm`), matching the scalar reference across all dense-band, sparse, sub-bound (`runs.bz2`), and bail edge cases.

---

## 2. Experimental design

- **Machine & toolchain:** Louis's physical Intel Core i9-10900K (unrestricted 10 physical cores / 20 CPUs, unlimited cgroup v2 quota checked across both scalar and dict `ab env --facts` shapes, `rustc 1.99.1`), clean git checkout, baseline x86-64 codegen (`RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`, and all `CARGO_PROFILE_RELEASE_*` unset).
- **Arms (same commit, isolated `CARGO_TARGET_DIR` per arm):**
  - **`base`:** default features (shipped decoder).
  - **`cand`:** `--features mtf-fold` (composed `mtf-fold` + `F8` + `bitmap_prescan_bmi2`).
  - **Distinct-binary VOID guard:** `binaries.json` records both SHA-256 digests; identical digests immediately fail `VOID`.
- **Corpora (shallow-safe materialization, independently hashed via C `libbzip2` `bz2.open`):**
  - `wikidata-x4`: `4x` multistream concatenation of `corpora/wikidata.bz2`, verified SHA-256 `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e` (`838,800,784 B`).
  - **All 6 guard corpora** (`ab gen <dir> 4`): `text`, `records`, `random`, `runs`, `pattern`, `onebyte`.
- **Thread grid & `ab` arms:**
  - `wikidata-x4`: **`k ∈ {1, 6, 8, 10}`** (`k = 1` pinned to core 0 via `mibz2-workers-lazy` so `OpenCells` is directly exercised at 1 worker; `k ∈ {6, 8, 10}` unpinned via production `mibz2`).
  - All 6 guard corpora: **`k ∈ {1, 8}`** (`k = 1` pinned via `mibz2-workers-lazy`; `k = 8` unpinned via production `mibz2`).
  - Total: `16` cells × `16` paired rounds × `2` arms = `512` timed processes (~20–25 minutes, under the 30-minute policy cap).
- **Paired protocol & slow-mode control (`#1240`):**
  - **`ROUNDS = 16`** interleaved alternating AB/BA paired rounds per cell (`ab run`).
  - **`--settle 2`**, `--max-busy 1.5`, and **`--prespin-ms 100`** (eliminating `--settle 0.2` slow-mode clock drops).
  - **`--machine-state`**: records `cycles_per_ref`, clock, and package temperature beside every timed repeat; `score` reports pooled paired geometric-mean 95% Student-t CIs, bootstrap paired medians, position-stratified CIs (`pos 0` vs `pos 1`), and `cycles_per_ref` ratios.
- **Exactness gate:**
  - Pre-sweep untimed `AB_SHA256=1` `ab child` on every one of the `16` `(corpus, k)` cells for both arms (`32` parity runs) verified byte- and SHA-256-exact against C `libbzip2`.
  - Every timed repeat (`512` decodes) verified for `err == ""`, exact `out`, and exact 64-bit `hash` matching `libbzip2`.

---

## 3. Frozen C6 Decision Rule (`ADOPT` / `DO NOT ADOPT` / `VOID`)

**`VOID`** (no adoption decision) if any prerequisite or integrity check fails:
- Non-i9 host, restricted CPU affinity or cgroup CPU quota, dirty tracked checkout, wrong `rustc` version, non-empty `RUSTFLAGS` or `CARGO_PROFILE_RELEASE_*`;
- Smoke run (`--smoke`), `--allow-any-host`, or any overridden grid/rounds/settle/prespin/features parameter;
- Identical `base` and `cand` binary SHA-256;
- Any parity, output length, `hash`, or `SHA-256` mismatch, any decode error, any missing or duplicate row, or any undefined/non-finite core CI.

**`ADOPT`** iff ALL of the following hold simultaneously:
1. **Exactness & safety:** 100% byte- and error-exact parity across all 32 untimed `AB_SHA256=1` runs and all 512 timed repeats, plus green `cargo test` and Miri (`0` UB, `#![forbid(unsafe_code)]` in `src/open/outq.rs`);
2. **`wikidata/1` speedup:** paired geometric-mean 95% CI upper bound **`<= 0.965`** (`>= 3.5%` 1-worker wall speedup);
3. **No primary regression:** across `wikidata/{1, 6, 8, 10}` and `text/{1, 8}`, NO cell has `t_ci95_lo > 1.000`;
4. **Zero guard regressions:** across all 12 guard cells (`{text, records, random, runs, pattern, onebyte} × {1, 8}`), NO cell has `t_ci95_lo > 1.020` OR `paired_median > 1.020`;
5. **Memory bounds:** paired median peak RSS ratio **`<= 1.020x`** on `wikidata/{1, 6, 8, 10}` and **`<= 1.030x`** across all 12 guard cells.

**`DO NOT ADOPT`** otherwise: record the complete 16-cell table and a scoped disposition in `frontier/dead-ends.tsv` naming the failing clause(s).
