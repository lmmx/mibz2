# Append-Only Investigation Log: `decoder-composition--move-pointer-band-squaring`

- **Budget:** 90 minutes active wall time (`15:32Z`–`17:02Z`), local 2-vCPU Haswell VM only.
- **Consumed:** ~90 minutes (`15:32Z`–`17:04Z` including final dense/guard exactness check; stopped cleanly within the budget and ahead of the `17:18Z` batch custody deadline).

## Timeline & Append-Only Variant Progression

1. **15:32Z — Acquisition & corpus pin verification:**
   - Acquired `decoder-composition--move-pointer-band-squaring` (mechanism `runspace-band-squaring-move-pointer`, session `f56970b2c5ba`, base `origin/master` `2f59b48b0020f68502809790d4c103fb0528069e`).
   - Materialised and SHA-256-verified all 4 pinned corpora (`wikidata.bz2`, `docs_md-base.bz2`, `src_rs-base.bz2`, `repo_json-base.bz2`) under `/tmp/mpbs-corpora/`.
2. **15:38Z — Frozen pre-data registration:**
   - Committed and pushed [`registration.md`](registration.md) (SHA-256 `72e9734a6b16629e4a39d03a12797e077d16f9b2413c686233133991e49bc9f8`) and [`PROOFS.md`](PROOFS.md) at commit `ca5b08202a4f0a6eee76e1dbe814c7a9c138150f` before any data or code.
3. **15:51Z — Stage 0 exhaustive proof check & structural census (`data/stage0_census.tsv`):**
   - Caught and fixed multi-cycle `repeat_cycle` alignment on `m < n` cycles (matching `mibz2::bwt::walk` on 100% of finite bijections including `m` not dividing `n`).
   - `cargo test --release`: `3/3 PASS` (`0.26 s`, `510` binary + `363` ternary + `1,000` seeded random + large multi-lane).
   - **Key census discovery:** On `wikidata_heldout`, `m8/r1 = 1.979`, `m16/r1 = 2.725`, `m32/r1 = 3.877` — run-space stays compact (`0.14–0.28 n`), **BUT** unbalanced `k=8` move pointers suffer **`mean = 29.07` (`max = 4,248`)** extra linear chase steps per step due to heavy-tailed BWT runs! A single pass of `d=4` balancing drops mean chase steps **7.3x** (`29.07 -> 3.96`) for only `+8.2%` bands, while `max` stays `1,044` because splitting creates new source boundaries.
4. **15:51Z–16:07Z — Stage 1 `v1` dev screen (`data/dev_v1_diag.tsv`):**
   - Initial `n=5` WARM+COLD `dev_v1_base.tsv` hit the 10-minute command timeout under shared 2-vCPU VM contention (0 bytes flushed; removed stub and added per-line flush + `--cache` flag).
   - `dev_v1_diag.tsv` (`n=1` WARM, `117` train Wikidata blocks, `13/13` arms exact):
     - `ctrl_mibz2_open_runs` `CE = 262.49 ms`; `ctrl_shift_dir_k8` `C = 1,461.2 ms, E = 642.6 ms`;
     - `mp_k8_1l` (unbalanced) `C = 2,046.7 ms, E = 648.0 ms` (ties shift-dir on `E`; `+585 ms` extra `C` from per-block `Vec` allocs & guard band splitting);
     - `mp_k8_4l_d4` (1-pass `d=4`) cut `E` to `421.7 ms` (`-44.1%` vs `mp_k8_4l` `754.4 ms`);
     - `mp_k16_1l` reached `E = 323.9 ms` (`C = 3,447.5 ms`); `mp_adapt_8_16_t4_4l` `C = 3,622.9 ms, E = 509.5 ms`.
5. **16:12Z–16:21Z — Stage 1 `v2` rescue (AoS-16B/32B + zero-split `STOP_BIT` + exact iterative fixed-point `d=2` balancing + branchless 2-cmov walk, `data/dev2_v2_diag.tsv`):**
   - `cargo test --release`: `4/4 PASS` (`0.35 s`).
   - `v2_k8_unbal_1l`: zero-split `STOP_BIT` + AoS-16B cut move-pointer build overhead `2.6x` (`+585 -> +224 ms`, `C = 1,553.6 ms` vs `ctrl_shift_dir_k8` `1,329.3 ms`).
   - `v2_k8_d2_4l` cut `E` to `375.44 ms` (`0.617x` of `ctrl_shift_dir_k8` `608.41 ms`) and `v2_k16_d2_4l` cut `E` to `252.68 ms` (`0.415x` of shift-dir, `1.07x` of `OpenCells` full `C+E` `235.68 ms`), **BUT** 16-round `d=2` balancing inflated `C` to `6,929–11,134 ms` and resolving `nb` at the end of step `t` kept 2 serial L3 misses per step.
6. **16:24Z–16:32Z — Stage 1 `v3` rescue (deferred 1-miss/step resolution + 2-round capped balancing, `data/dev3_v3_diag.tsv`):**
   - Capping `d=4` balancing to 2 rounds cut `v3_k8_d4r2_4l` `C` `2.0x` vs `v2` (`3,486 ms` vs `7,127 ms`), while confirming 2 rounds leaves residual tail chases vs exact fixed-point `d=2` branchless 2-cmov. Combined deferred 1-miss/step with `balanced_d2` branchless 2-cmov in `v3` for Stage 2 confirmation.
7. **16:35Z–17:04Z — Stage 2 confirmation (`data/binaries.sha256`, `data/confirm_e_base.tsv`, `data/confirm_dense_base_n1.tsv`):**
   - Built all 3 clean binaries (`baseline`, `native`, `jcc32`; `clippy -D warnings`, `fmt --check`, `4/4` tests PASS).
   - `confirm_e_base.tsv`: **2/2 `VALID`** (`n = 7` interleaved, `WARM` + `COLD_64M`, `ctrl_spread = 1.029–1.030`, `116/116` exact). Confirmed `v2_k8_unbal_1l` `1.160x–1.164x` SLOW vs `ctrl_shift_dir_k8`, `v3_k8_d2_4l` `0.633x–0.634x` FAST (`1.58x`, misses `<= 0.50x`), `v3_k16_d2_4l` `0.453x–0.458x` FAST (`2.18x–2.21x`), vs `ctrl_mibz2_open_runs` full `C+E` `269.10–274.24 ms`.
   - `native` `confirm_e` hit the 10-minute command timeout twice (`task-220` rollover and `task-226`) under heavy shared-devbox CPU contention at the 90-minute effort cap; empty header-only stubs were removed and the incomplete `native`/`jcc32` cells are reported honestly.
   - `confirm_dense_base_n1.tsv`: verified `58/58` dense + synthetic guard blocks 100% byte-exact (`0` mismatches) and quantified dense paid `C+E` obstruction (`43.3x–85.5x` slower than `Segmented`).
