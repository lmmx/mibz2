# Protocol: Composing PackedQuantumV4, Self-Describing/Collective Spelling, Safe Uninit Output Lifetimes, and Uniform Branchless Induce

- **Investigation:** `decoder-composition--packed-quantum-uninit-spell`
- **Mechanisms:** `packed-quantum-collective-spell`, `uninit-out-buffer-lifetime-osf`
- **Baseline pin (`origin/master`):** `9a8eecd7db23414e8abb05f2669be5d58621fcd5` (post-#3468 production OpenCells 4–7 workers)
- **Frozen:** before any probe code execution or timing measurements.

## 1. Research Question

Can composing orthogonal demonstrated OSF mechanisms —
1. **`U` (`UninitOut`, #3485 `M2b`)**: tightly encapsulated `MaybeUninit<u8>` output-buffer lifetime management eliminating 100% of `out.resize(n + INLINE, 0)` `memset` across `OutQ16`, `FlatUninit`, `fill_fwd_overlap`, and OSF tour Phase 1/2 (on both fresh and recycled buffers),
2. **`P` (`PackedQuantumV4`, #3482)**: economical inline-packed 1024 B quantum pages (`[mask: u32][lits: 32 B][words: 2*wcnt B]`, `-32%` tail tape) via AVX2 literal/mask extraction + branchless `PSHUFB` LUT8 compaction (with pure-safe branchless SWAR fallback), collective `tzcnt(mask)` literal-run emission (zero `inline16[0..256]` lookups), and compact packed-page evacuation (`-66%` evac traffic vs stock),
3. **`S` / `SD` (`SelfDesc16` / `Slot16(dedup)` + `InlineLong`, #3485 `M3b`/`M3e`, #3492)**: self-describing 16-byte short slots (`slot[15] = len` for `len <= 15`, `0xFF` for `LONG`, borrowed `&slots[w]` eliminating separate `widths[w]` lookup), tested both without (`S`) and with (`SD`) 2048-entry short-word deduplication, paired with zero-PLT inline `LONG` copy,
4. **`W` (`W_SPELL_V4`, #3481)**: pure-safe 16-code register-packed wide-bitmask collective spelling + packed-`u16` evacuation on standard 512 B `u16` pages as a head-to-head control against `P` on the same `U + S` substrate, and
5. **`O` (`ord_regw_pre`, #3487)**: single-pass `ordered_lists_narrow` + register-cached `(word_x, word_y)` + pre-copy `long_hash_plus` in `induced_out_scratch_flat` (pure safe Rust) —

deliver additive, non-interfering physical decoder gains over current production `origin/master` across complete public-reader (`BzReader::parallel_in_memory` lent and read), complete contiguous whole-output (`decode_parallel`), and sequential (`seq`) contracts on Wikidata ×4 (838.8 MB) and off-Wikidata guard corpora (`text`, `runs`, `pattern`, `random`, `records`), including allocation, CRC verification, malformed-input parity, and final consumption?

## 2. Exactness & Safety Gate (Gate 0 — Mandatory Before Any Timing Counts)

1. `cargo test --release --locked --lib` passes 100% on the staged candidate (including `open::*`, `open::b5::*`, `open::checks::*`, `open::allocation_tests::*`, `pooled::*`, and new `packed_quantum_uninit_tests::*` covering tiny-block `FlatUninit` fallback, dirty `0xA5` spare capacity poison, off-cycle thick strips, evacuation mid-quantum/mid-LONG/page-boundary, and `q_cnt == 255` page splits).
2. Byte-exact SHA-256 parity against unmodified `stock` on:
   - `wikidata.bz2` (431 blocks, 209,700,196 B, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`) across `pool_lent`, `pool_read`, `decode_parallel`, `seq`.
   - `wikidata_x4.bz2` (1,724 blocks, 838,800,784 B, streaming `ab` hash `0bb184f44d120804`) across `pool_lent`, `pool_read`, `decode_parallel`, `seq`.
   - Guard corpora: `text.bz2`, `runs.bz2`, `pattern.bz2`, `random.bz2`, `records.bz2`.
3. Exact `ErrorKind` parity on all malformed fixtures in `research/composition-probes/fused-adaptive-open-stack/data/malformed/` across `decode_parallel`, `BzReader::parallel_in_memory`, and `seq`.
4. Assembly audit (`objdump -d`): zero `vzeroupper` inside hot loops; single 16-byte `movups` stores for `SelfDesc16` and AVX2 `pshufb` compaction without register spills.
5. B5 safety proof (`B5.md`) documenting every `unsafe` block, confined to the `uninit_out` / `packed_quantum_uninit` modules while keeping all other modules `#![forbid(unsafe_code)]`.

## 3. Experimental Arms (Factorial / Causal Ablation)

Root `src/`, `Cargo.toml`, `Cargo.lock`, and `bench/workstation-queue.txt` remain untouched. All builds are staged into `target/`.

| Arm | Constituents | Role |
|---|---|---|
| `stock` | Unmodified `origin/master` (`9a8eecd7`) | Production control |
| `base` | Staged binary, all flags off | Zero-drift overlay control |
| `u` | `UninitOut` (`M2b`) | Constituent 1: zero-init output lifetime |
| `p` | `PackedQuantumV4` (AVX2 + `FAST_P2`) | Constituent 2: economical quantum pages |
| `p_safe` | `PackedQuantumV4` (pure-safe SWAR) | Safe fallback floor for `P` |
| `s` | `SelfDesc16` (no dedup) + `InlineLong` | Constituent 3a: self-describing slot + zero-PLT LONG |
| `sd` | `Slot16` (2048-dedup) + `InlineLong` | Constituent 3b: deduped Slot16 + zero-PLT LONG |
| `w` | `W_SPELL_V4` (safe 16-code wide-bitmask) | Head-to-head collective spelling control |
| `o` | `ord_regw_pre` (#3487) | Constituent 4: uniform branchless induce |
| `u_sd` | `U + SD` | #3485 `u3_full` reproduction on master |
| `p_s` | `P + S` | Economical quantum + SelfDesc16 without `U` |
| `p_sd` | `P + SD` | Tests whether short dedup pays under `P` |
| `p_u` | `P + U` | PackedQuantumV4 directly on `MaybeUninit<u8>` |
| `w_u_s` | `W + U + S` | Wide-bitmask 512B `u16` vs PackedQuantum on `U + S` |
| `p_u_s` | `P + U + S` | Core 3-way composition (zero-hash SelfDesc16) |
| `p_u_sd` | `P + U + SD` | Core 3-way composition (deduped Slot16) |
| `p_u_s_o` | `P + U + S + O` | Full 4-way composition (zero-hash SelfDesc16 + induce) |
| `p_u_sd_o` | `P + U + SD + O` | Full 4-way composition (deduped Slot16 + induce) |

## 4. Measurement Protocol & Frozen Decision Rule

### Stage 1: Deterministic Callgrind + VM Mechanism Screen
- **Callgrind** (`--cache-sim=yes --branch-sim=yes`, `I1=32768,8,64 D1=32768,8,64 LL=2097152,16,64`) on `w00.bz2` (first Wikidata window, 37 blocks, ~19.8 MB) for BOTH `pool_lent` (recycled buffers) and `decode_parallel` (fresh whole-output buffers) across all arms. Records `Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bcm`, `Bi`.
- **VM Screen:** `N=6` reversed paired rounds on `wikidata.bz2` (`pool_lent 2T` and `decode_parallel 2T`) to rank compositions, test additivity, and prune dominated variants (preserving all negative results).

### Stage 2: Separate-Binary Fat-LTO Dual-Build Confirmation (`default` + `JCC-32B`)
- Clean zero-dispatch separate binaries (`lto = "fat"`) compiled in both `default` and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=jcc+fused+jmp`).
- **Primary workload:** `wikidata_x4.bz2` (838,800,784 B) on `pool_lent 2T`, `pool_read 2T`, `decode_parallel 2T`, and `seq 1T`; `N=8` reversed paired rounds (`A-B` / `B-A`), untrimmed.
- **Metrics:** paired geometric mean ratio and pointwise 95% t-CI on API/wall time, process CPU (`os.wait4`), minor page faults, and peak RSS.
- **Guard corpora:** `text.bz2`, `runs.bz2`, `pattern.bz2`, `random.bz2`, `records.bz2` (`N=4` reversed pairs on `pool_lent 2T` and `decode_parallel 2T`).

### Frozen Decision Rule (VM -> Physical i9 Cooperative Recipe)
- **PREPARE-I9:** Winning composed candidate passes Gate 0, achieves 95% CI upper bound `< 0.97` on `wikidata_x4.bz2` `pool_lent` CPU/wall in BOTH `default` and `JCC-32B`, achieves 95% CI upper bound `< 1.00` on `wikidata_x4.bz2` `decode_parallel`, strictly improves over each individual constituent (`U`, `P`, `S`, `O`) on Callgrind `Ir`/`Dw` and VM CPU, stays within `<= 1.02x` peak RSS, and shows no guard corpus regression (`CI lower > 1.02`).
  - Action: package complete, frozen physical i9 cooperative recipe (`bench/cooperative/bench-packed-quantum-uninit-spell-i9.json`, `stage.py`, `child.sh`, `driver.rs`, `tests.rs`, `score.py`, `test_score.py`, `B5.md`), verify with `bench/test_cooperative.py`, `test_score.py`, and `score.py --carry`, and request independent B5 + workstation review.
- **PARTIAL / STOP:** If composition loses constituent gains or fails guards, record exact causal attribution and scoped negative findings without preparing an i9 recipe.

## 5. Finite Effort & Compute Budget
- VM compute budget: <= 60 minutes total across Stage 1 Callgrind, Stage 1 screen, Stage 2 dual-build confirmation, tests, and recipe verification.
- Workstation i9 budget (if `PREPARE-I9` triggers): 1 cooperative mechanism/comparative-development recipe, `batches = 2`, `rounds_per_batch = 10`, `batch_seconds = 600`, `budget_seconds = 1200` (unqueued until independent B5 + workstation review passes).
