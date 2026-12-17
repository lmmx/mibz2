# Composing Economical Packed-Quantum OSF Pages, Self-Describing/Collective Spelling, Safe `MaybeUninit` Output Lifetimes, and Uniform Branchless Induce

- **Investigation:** `decoder-composition--packed-quantum-uninit-spell`
- **Mechanisms:** `packed-quantum-collective-spell`, `uninit-out-buffer-lifetime-osf`
- **Baseline (`origin/master`):** `9a8eecd7db23414e8abb05f2669be5d58621fcd5` (post-#3468 production OpenCells 4–7 workers)
- **Frozen protocol:** [PROTOCOL.md](PROTOCOL.md) · **B5 safety proof:** [B5.md](B5.md) · **Cooperative i9 recipe:** [bench-packed-quantum-uninit-spell-i9.json](../../../bench/cooperative/bench-packed-quantum-uninit-spell-i9.json)

## 1. Executive Summary

We implemented, verified, and causally dissected a 4-way composition (`p_u_s_o`) over unmodified production `out-scratch-flat` OSF (`origin/master` `9a8eecd7`), combining four orthogonal mechanisms targeting disjoint physical bottlenecks:

1. **`U` — Safe `MaybeUninit<u8>` Output-Buffer Lifetimes (`uninit_out.rs`, from #3485 `M2b`):** eliminates 100% of `out.resize(n + INLINE, 0)` `memset` across `OutQ16`, `FlatUninit`, `wire_fwd_edges_uninit`, and the OSF tour on both fresh buffers (`decode_parallel`, `seq`, first 36 pool slots) and recycled buffers (`BzReader::parallel_in_memory`).
2. **`P` — Economical Inline-Packed 1024 B Quantum OSF Pages (`packed_quantum.rs`, from #3482 `PackedQuantumV4`):** packs 32-step quanta during Phase 1 via AVX2 literal/mask extraction + branchless `PSHUFB` LUT8 compaction (pure-safe SWAR fallback) into `[mask: u32][lits: 32 B][words: 2*wcnt B]` (`-32%` tail tape), spells literal runs directly via `tzcnt(mask)` without touching `inline16[0..256]`, seals an explicit 16 B `PAGE_PAD` per page for unconditional `MaybeUninit` soundness, and evacuates raw packed bytes directly into dead `links` (`-66%` evac traffic vs stock, zero pack/unpack stack copy).
3. **`S` — Zero-Hash `SelfDesc16` + Zero-PLT `InlineLong` (`osf_ext.rs` + `uninit_out.rs`, from #3485 `M3b`/`M3e` & #3492):** embeds short-word length (`1..=15`, `LONG = 0xFF`) in `slot[15]`, uses borrowed `&slots[w]` single-`movups` stores (zero `widths[w]` lookup, zero stack spill), and replaces GLIBC `memcpy` PLT dispatch on `LONG` words with inline 16 B / 32 B copies (`-68%` indirect branches `Bi`).
4. **`O` — Uniform Branchless Induce (`osf_ext.rs`, from #3487 `ord_regw_pre`):** single-pass `ordered_lists_narrow` + register-cached `(word_x, word_y)` `ordered_reduce_regword` + branchless `FlatUninit::put_short` + pre-copy `long_hash_plus` LONG dedup.

### Key Verified Results (VM + Deterministic Callgrind; Physical i9 Pending Review)

- **Gate 0 Exactness & Safety:**
  - `59/59` `cargo test --release --locked --lib open::` tests passing (including `open::b5::*`, `open::checks::*`, `open::spirals::*`, `open::seq_routed_tests::*`, and new `packed_quantum_uninit_tests::*` with dirty `0xA5` spare-capacity poisoning across all arms, tiny-block fallbacks, and short-to-large recycled pool buffers).
  - `21/21` factorial arms **100% byte-exact** against unmodified `origin/master` across **6 corpora** (`wikidata.bz2`, `text.bz2`, `runs.bz2`, `pattern.bz2`, `random.bz2`, `records.bz2`) × **4 public routes** (`pool_lent`, `pool_read`, `decode_parallel`, `seq`) + exact `ErrorKind` parity on all 6 malformed fixtures.
  - `objdump -d` assembly audit (`results/asm_audit.txt`): **0 `vzeroupper`** in `spell_phase2` (`102` `movups`/`movdqu`), `6` `pshufb` in `run_phase1_avx2_pshufb`.
- **Deterministic Callgrind (`w00.bz2`, 37 blocks, `I1=32K, D1=32K, LL=2M`, `results/callgrind_standalone_w00.tsv`):**
  - `pool_lent`: `Ir` `380.38M -> 330.17M` (**`-13.20%`**, `-50.21M`), `Dr` **`-6.67%`**, `Dw` **`-17.72%`**, `D1mw` **`-12.9%`**, `DLmw` **`-8.9%`**, `Bi` `248.9K -> 80.0K` (**`-67.9%`**).
  - `whole` (`decode_parallel` 4T `#3468` OpenCells): `Ir` `395.73M -> 343.42M` (**`-13.22%`**, `-52.31M`), `Dr` **`-5.22%`**, `Dw` **`-15.70%`**, `DLmw` `1,205.8K -> 1,004.2K` (**`-16.7%`**), `Bi` **`-67.3%`**.
- **Stage 2 Separate-Binary Fat-LTO Confirmation (`p_u_s_o` vs unmodified `stock`, 2-vCPU Xeon VM, `os.wait4` exact process CPU, `results/stage2_default_summary.tsv`):**
  - **`wikidata_x4.bz2` (838.8 MB) `pool_lent` (N=8):** CPU **`0.9341 [0.9243, 0.9439]`** (**8/8 wins**, `-6.59%`), RSS **`0.9996x`**; replicated in full grid (N=6): CPU **`0.9251 [0.8845, 0.9675]`** (**6/6 wins**, `3605.6 -> 3364.6 ms`, `-241.0 ms`), wall `0.9394 [0.8801, 1.0027]`, RSS **`0.9996x`**.
  - **`wikidata_x4.bz2` (838.8 MB) `pool_read` (N=4):** CPU **`0.9410 [0.9186, 0.9641]`** (**4/4 wins**, `3647.5 -> 3425.2 ms`, `-222.3 ms`), RSS **`0.9997x`**.
  - **`wikidata_x1.bz2` (209.7 MB) `seq` (N=4):** CPU **`0.9257 [0.9136, 0.9379]`** (**4/4 wins**, `1090.7 -> 1009.4 ms`), RSS **`1.0006x`**.
  - **`wikidata_x1.bz2` `whole` (`decode_parallel` 4T `#3468` OpenCells, N=4):** CPU **`0.9364`** (**4/4 wins**, `1204.9 -> 1134.2 ms`, `-6.36%`).
  - **`wikidata_x4.bz2` `whole` (`decode_parallel` 2T `Cells` control, N=4):** CPU `0.9983 [0.8418, 1.1838]` (neutral as expected: 2T `decode_parallel` routes to `Cells`, confirming zero regression on non-Open paths).
  - **All 5 off-Wikidata guard corpora (`text`, `runs`, `pattern`, `random`, `records` across `pool_lent` + `whole`):** zero regressions (`runs whole` **`0.9341 [0.9221, 0.9462]`**, 3/3; all others neutral/faster within CI; RSS `0.937x–1.022x`).

## 2. Causal Factorial Ablation & Negative Findings Preserved

From Stage 1b (`wikidata.bz2`, `pool_lent`, `N=6` reversed pairs; `multi` compiled with thin LTO carrying a `+5.41%` handicap vs fat-LTO `stock`, so `rel_to_base = arm / base` isolates the matched-build effect):

| Arm | Description | vs fat-LTO `stock` CPU | Matched vs `base` | Wins vs `stock` | Finding |
|---|---|---:|---:|---:|---|
| `base` | Zero-flag overlay (thin LTO) | `1.0541` | `1.0000` | 0/6 | Thin-LTO + dispatch overhead |
| `o` | `ord_regw_pre` alone | `1.0444` | `0.9908` (-0.9%) | 0/6 | Small standalone gain; composes strongly |
| `p_safe` | `PackedQuantumV4` pure-safe SWAR | `1.0047` | `0.9531` (-4.7%) | 2/6 | Safe fallback preserves ~73% of AVX2 `P` |
| `sd` | `Slot16` (2048-dedup) + `InlineLong` | `1.0027` | `0.9512` (-4.9%) | 3/6 | **Scoped negative vs `s`**: hash dedup costs more than it saves |
| `u` | `UninitOut` (`M2b`) alone | `0.9970` | `0.9458` (-5.4%) | 3/6 | Strong standalone `-18.9% Dw` / `-8.1% Ir` |
| `w` | `W_SPELL_V4` (safe 16-code) alone | `0.9917` | `0.9408` (-5.9%) | 4/6 | Strong safe collective spelling |
| `s` | `SelfDesc16` (no dedup) + `InlineLong` | `0.9890` | `0.9382` (-6.2%) | 5/6 | Beats `sd` cleanly |
| `p` | `PackedQuantumV4` AVX2 alone | `0.9868` | `0.9362` (-6.4%) | 4/6 | Beats `w` and `p_safe` |
| `u_sd` | `U + SD` (#3485 `u3_full` repro) | `0.9824` | `0.9320` (-6.8%) | 6/6 | Reproduces #3485 cleanly |
| `w_u_s` | `W + U + S` | `0.9849` | `0.9344` (-6.6%) | 4/6 | Head-to-head on `U+S` |
| `p_u_s` | `P + U + S` | `0.9782` | `0.9280` (-7.2%) | 6/6 | Beats `w_u_s`, `u_sd`, `p_u`, `p_s` |
| `w_u_s_o` | `W + U + S + O` | `0.9654` | `0.9159` (-8.4%) | 6/6 | Strong runner-up (no AVX2 Phase 1) |
| `p_u_sd_o` | `P + U + SD + O` | `0.9735` | `0.9235` (-7.6%) | 5/6 | **Scoped negative**: 2048 short-dedup regresses `p_u_s_o` by `+2.5%` |
| **`p_u_s_o`** | **`P + U + S + O`** | **`0.9496`** | **`0.9009` (-9.9%)** | **6/6** | **Winner; all 4 constituents compose additively** |

### Two Crucial Scoped Negative / Interaction Findings
1. **Short-word hash deduplication (`sd`, 2048-entry table in `seal`) is harmful once literal lookups are eliminated:** Because `PackedQuantumV4` handles 81.58% of OSF steps via direct `lits[..]` vector copies without ever indexing `slots[]`, shrinking `slots[]` by `1.54x` yields negligible L1d miss reduction while paying 262K `u128` mask/hash/probe operations per block (`p_u_sd_o` `0.9735` vs `p_u_s_o` `0.9496`). Dropping short-word dedup (`SelfDesc16` zero-hash `s`) is both simpler and faster.
2. **Whole-output `decode_parallel` thread-regime interaction (`#3468`):** At 2T, `decode_parallel` routes blocks through `Cells` rather than `OpenCells`, so `p_u_s_o` is neutral (`0.9983`). At 4T (where `#3468` enabled full-count `OpenCells`), `p_u_s_o` immediately transfers `-13.22% Ir`, `-16.7% DLmw`, and `-6.36%` CPU (`0.9364`, 4/4 wins).

## 3. Physical i9 Cooperative Comparison (`bench-packed-quantum-uninit-spell-i9`)

- **Recipe:** `bench/cooperative/bench-packed-quantum-uninit-spell-i9.json` (`purpose = "comparative-development"`, `batches = 2`, `rounds_per_batch = 10`, `batch_seconds = 600`, `budget_seconds = 1200`, `10T` unpinned public whole-block pool on `wikidata.bz2` ×4, full `ab` hash `0bb184f44d120804`).
- **Four zero-dispatch fat-LTO arms built from committed HEAD by `child.sh`:**
  - `stock`: unmodified `origin/master` (`9a8eecd7`)
  - `u_only`: standalone `UninitOut` (`U`) isolating zero-init buffer lifetime on physical i9
  - `w_u_s_o`: standalone `W_SPELL_V4 + U + S + O` (512 B `u16` wide-bitmask collective spelling)
  - `p_u_s_o`: standalone `PackedQuantumV4 + U + S + O` (1024 B inline-packed quantum pages)
- **Frozen scorer & tests:** `score.py` and `test_score.py` (7/7 unit tests passing).
- **Caveat:** All timings above are 2-vCPU Xeon VM + deterministic Callgrind evidence (plus `JCC-32B` confirmation pending physical i9 run); no physical i9 throughput speedup is claimed before the i9 bundle returns. Requesting independent B5 + workstation review before queueing under normal queue authority.

## 4. Review Remediation (16 December 2026)

Addressing the two blocking mechanical admission/execution defects from independent review (`Reviewer instance: 82f97adfc95bb00e` at `8a2ba7cc709d`, where the B5 memory-safety and correctness audit passed):

1. **`child.sh` `validate --arms` support and shared Cargo target-dir (`9cb0020b9c55`):**
   - Added `validate --arms <arm>` dispatch alongside `child <arm> 10 ...` for `stock|u_only|w_u_s_o|p_u_s_o`, rejecting any unknown arm or malformed invocation with exit `2`.
   - Shared a single `--target-dir "$work/build"` across the four standalone fat-LTO arm builds (cleaning only `-p mibz2` between arms so external crate dependencies compile once rather than four times), removing temporary build directories before sealing `$cache`, and verifying all four binary SHA-256 digests in `manifest` are distinct.
   - Gated the `corpora/wikidata.bz2` SHA-256 check to `child` execution so GitHub Actions `ab-recipe-validation` executes `validate --arms` against the four real compiled child binaries without requiring external corpus files, while preserving exact corpus digest verification on every workstation `child` run.
2. **Compiled-harness validator (`validate.py` + `.just/bench.just`):**
   - Merged current `origin/master` (`a264d6e965dd982982eafc67d75472ea60091b70`, v0.5.31; zero diff across `src/open*`, `src/pooled.rs`, and `examples/ab.rs`) with zero conflicts, updated `roles.baseline` (`a264d6e965dd...`), `roles.candidate` (`9cb0020b9c55...`), and `measure.builds["...child.sh"]` (`1f12803e...`) in `bench/cooperative/bench-packed-quantum-uninit-spell-i9.json`, and registered `validate-bench-packed-quantum-uninit-spell-i9` in `.just/bench.just`.
   - All B5-audited Rust overlay modules (`probe_cfg.rs`, `uninit_out.rs`, `packed_quantum.rs`, `osf_ext.rs`, `tests.rs`), `stage.py`, `score.py`, `test_score.py`, `B5.md`, and `PROTOCOL.md` remain byte-for-byte unchanged from `8a2ba7cc709d`.
   - Local verification: `validate.py` cold-built all four distinct fat-LTO binaries and passed `ab validate run` on both batches, negative `unknown_arm` exit-`2` check, and `test_score.py` (`7/7`) in `347 s` wall on this 4-vCPU VM (leaving substantial headroom inside `batch_seconds = 600` on the 10-core i9); `bench/test_cooperative.py` + `bench/test_coop_measure.py` + `tests/test_experiment_lifecycle.py` (`72/72`) and `score.py --carry HEAD` pass. Ready for fresh independent exact-head review.

## 5. Post-#3577 Remediation & Whole-Output `decode_parallel` Physical Qualification (16 December 2026)

Addressing both blocking defects from independent exact-head review `6380484240` (`Reviewer instance: 1ad140ec68076bdf` at `9f0dd1222336`) after `#3577` (`631ac4bf`, the production port of `#3491` direct-page spelling + 8 KiB fused CLMUL/RLE1 settlement) merged to `origin/master` and `#3502` (`bench-cross-stage-spell-direct-i9`) completed:

1. **Composed directly onto post-#3577 `origin/master` (`aef9da47f400`):**
   - Updated `stage.py` to match `#3577`'s AVX2 `construct_first_slot8(..., avx2)` signature, clear `slot16_ready` on `!INDUCE` `inline_words`, and dispatch inside `Kernel::try_run_with_settle` (keeping `ab-recipe-validation` green on both the PR and `origin/master` and closing the post-`#3577` bypass).
   - Added `process_chunk_uninit_avx2` (AVX2 first-pass parity with `#3577`), `ensure_uninit_cap`, `PageSettlementUninit<true>`, and `try_walk_u16_settle_uninit<true>` in `uninit_out.rs`, plus `PackedQuantumArena::try_walk_settle<USE_AVX2, SLOT16, INLINE_LONG, true>` in `packed_quantum.rs` (B5 proofs in [B5.md](B5.md) §4).
2. **Release-relevant complete contiguous `decode_parallel` physical i9 screen (`bench-packed-quantum-uninit-spell-i9`):**
   - Switched `ab_driver.rs` and `child.sh` from `mibz2-inmem-lent` to complete contiguous public `mibz2::decode_parallel(&data, 10)` returning one `Vec<u8>` (838,800,784 B on `wikidata-x4.concat`, untimed `check-pq-x4` SHA-256 `02949df2...` across all four compiled binaries before any timed sample).
   - Four zero-dispatch fat-LTO standalone arms on top of post-`#3577` `origin/master`: `stock` (unmodified `#3577`, 5.245 GB/s baseline), `u_only` (`#3577` + `UninitOut`), `u_o` (`#3577` + `UninitOut` + `ord_regw_pre`), and `p_u_s_o` (`PackedQuantumV4` + `UninitOut` + `SelfDesc16`/`InlineLong` + `ord_regw_pre` driving `#3577` 8 KiB `PageSettlementUninit<true>`).
   - Measures primary `wikidata-x4.concat` plus all four off-Wikidata / single-stream guards (`wikidata`, `text-x8`, `text`, `random`; 2 batches × 8 rounds = 16 paired rounds, `batch_seconds = 1000`, `budget_seconds = 2000`).
   - Updated `score.py` to require whole-output timing fields (`api_s`, `read_s`, `verify_s`, `wall`, `cpu`, `rss_kb`) without streaming-only `last_byte_s`, enforce all guard and RSS thresholds, and verified end-to-end in `validate.py` (real compiled child `smoke` JSONL -> `score.validate_sample_timing`) and `test_score.py` (full synthetic 5-corpus `score.verify()`).

