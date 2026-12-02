# Frozen Pre-Data Registration: `openlf-decoupled-overlaid`

- **Investigation:** `decoder-composition--openlf-decoupled-overlaid`
- **Entry programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `openlf-decoupled-reverse-batch-walk`, `openlf-overlaid-aos6-composition`
- **Base `origin/master` commit:** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Draws on (provenance only):**
  - `research/composition-probes/open-lf-seq-wire@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `research/composition-probes/wide-overlaid-pipelined-open@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `decoder-composition--decoupled-open-pipeline@aba4d39fed36307fdc4e5f9b51e1c7ca6fd7a044`
- **Safety & isolation:** `#![forbid(unsafe_code)]` across the entire standalone crate under `research/composition-probes/openlf-decoupled-overlaid/`; zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

## 1. Frozen Question & Architectural Hypothesis

Three independent safe-Rust `OpenCells` mechanisms were recently established in isolation, and each leaves an unresolved obstruction that the others directly target:

1. **Backward-LF `OpenLF` (`open-lf-seq-wire`, PR #2360):** Reversing retained-row wiring from `FL` to `LF` eliminates `OutQ16`, `within_cap`, and `out.resize(n + 16, 0)` zero-fill, cutting dense Open (`[0.15, 0.21)`) pure Open `Ir` by `-23.9%` and wall by `-15.8%..-20.2%` (`0 B` extra scratch). However, on low-density `open_low_rn` (`m/n ≈ 0.082`), `OpenLF` stalled at `1.003–1.072x` because:
   - Coupled 4-lane backward `WalkLf::run_4` paid `+8.3%..+10.9%` extra `Ir` on backward `LONG`/cursor math while staying at `K = 4` LFBs;
   - Its unpacked `SoA` variant allocated `+180–203 KiB` separate heap instead of zero-heap `edges` overlay.
2. **Zero-Heap `OverlaidAos6` + `Slot4` (`wide-overlaid-pipelined-open`, PR #2361):** Overlaying unpacked AoS6 nodes (`&mut [[u32; 6]]`) and AoS4 rules (`&mut [[u32; 4]]`) onto `edges` via safe `as_chunks_mut` cuts `Induced` `Ir` by `-17.5%..-21.0%` at `0 B` extra heap. In forward `OpenCells`, however, `LIMIT > 16` regressed because `OutQ16` had to issue 2×32B stores in Pass 1, and coupled `K > 4` walks saturated x86-64's 16 GPRs.
3. **Decoupled `K`-Lane Chase-and-Spell (`decoupled-open-pipeline`, PR #2343, provisional):** Decoupling `K = 8..12` pure pointer-chase lanes into an L1-hot `[u16; B]` code buffer from single-lane `spell_batch` broke through the 16-GPR walk ceiling (`-11.2%..-18.0%` walk time via LFB MLP at `<= 80 KiB` arena), but its full-worker stack allocated `+636–851 KiB` separate SoA scratch and retained forward `OutQ16` + `Slot8`.

**Core question:** When composed together in `#![forbid(unsafe_code)]` at **`0 B` extra endpoint heap and `<= 80 KiB` walk arena** (`0 B` extra RSS):
1. Does **`OpenLF` + `OverlaidAos6` + `DecoupledLfWalk`** (`K = 8..12`, `S = 16..64` anchor balancing, comparing direct single-lane right-aligned backward spelling `BackRa` vs reverse-batch forward spelling `RevFwd_L1Buf`, and `LIMIT ∈ {16, 24, 32}` without `OutQ16`) decisively beat shipped `OpenCells` across **all** Open density regimes (`open_low_rn`, `open_mid_rn`, `open_dense_rn`, `open_low_rn_runts`, `keyed_r08`, `keyed_r13`)?
2. In a matched same-binary architectural showdown where **both** orientations receive zero-heap `OverlaidAos6` and `Decoupled K=8 S=32 SLAB=2048 B=128`, how does **Backward `OpenLF`** compare against **Forward `Slot4` (`Ctrl_Fwd_Sota`)** across `m/n` density regimes, and where is the exact crossover?
3. Does eliminating `OutQ16` + `within_cap` shift the profitable **`OpenLF` vs `Segmented`** crossover on dense real-text blocks (`r/n ∈ [0.15, 0.35)` from repository markdown/Rust/JSON files)?

## 2. Frozen Arms & Controls (Single `#![forbid(unsafe_code)]` Binary)

- **`Ctrl_Shipped`**: Verbatim shipped `OpenCells` (`OutQ16` + packed `Induced` + `wire_fwd` + 4-lane `lanes::walk`, `LIMIT=16`).
- **`Ctrl_Segmented`**: Shipped `mibz2::bwt::Segmented` (dense crossover control).
- **`Ctrl_Fwd_Sota`**: Composed forward state-of-the-art (`Slot4` A6a + `OverlaidAos6` `0 B` extra A6b + `wire_fwd` + `Decoupled K=8 S=32 SLAB=2048 B=128` forward walk, `LIMIT=16`, `<= 80 KiB` arena).
- **`Arm_LF_C4_L16`**: `OpenLF` (`FastRecords`, `0 OutQ16`, `0 memset`) + `OverlaidAos6` (`0 B` extra) + coupled 4-lane `WalkLf::run_4` (`LIMIT=16`).
- **`Arm_LF_D_BackRa`**: `OpenLF` + `OverlaidAos6` (`0 B` extra) + `DecoupledLfWalk (BackRa)` sweeping `K ∈ {4, 8, 12}`, `S ∈ {16, 32, 48}`, `B ∈ {64, 128}`, `LIMIT ∈ {16, 24, 32}` (maintaining `K*SLAB + S*SLAB <= 80 KiB` for primary `<= 80 KiB` arena configurations, e.g., `K=8, S=32, SLAB=2048` = `80 KiB`).
- **`Arm_LF_D_RevFwd`**: `OpenLF` + `OverlaidAos6` (`0 B` extra) + `DecoupledLfWalk (RevFwd_L1Buf)` (standard left-aligned `inline[code]`, zero `inline_ra`, L1d 4 KiB forward batch buffer copied backward into `lane.slab`).
- **`Arm_LF_Rescue` (bounded Stage-2 slot):** If Callgrind + disassembly reveal an additional zero-heap `Pass1`/`Wire` or `Walk` improvement (e.g., wider 8-element sequential wire fast path, pre-split `p` hoisting, or `S`-anchor utilization tuning), freeze its exact variant before Stage-3 confirmation.

## 3. Frozen Exactness & Safety Gate (Rule 0 — Mandatory Before Timing)

1. `#![forbid(unsafe_code)]` across every module; `cargo clippy --release --all-targets -- -D warnings` clean.
2. **Exhaustive finite columns:** 100% byte-identical to `mibz2::bwt::Plain` on all $2^n$ binary columns ($n = 1..=8$) × all marks $p \in [0, n)$ × limits `{1, 2, 3, 4, 16}` and all $3^n$ ternary columns ($n = 1..=5$) × all marks × limits `{1, 2, 16}` across all candidate arms (`Ctrl_Fwd_Sota`, `Arm_LF_C4_L16`, `Arm_LF_D_BackRa`, `Arm_LF_D_RevFwd`).
3. **Edge-case & boundary stress:** Single-byte `n = 1..8192`, multi-cycle periodic columns, `mark` inside thick strip, `m ∈ {255, 256, 257, 65535, 65536}`, wide-node fallback (`ns > 21,844`), `LONG` words (`> 16`, `> 2048`, `> 4096` bytes spanning multiple slabs), `K ∈ {4, 8, 12}` × `S ∈ {16, 32}` × `B ∈ {32, 64, 128}` anchor-hit boundary placements, and 250 seeded random columns.
4. **Corpus & real-text parity:** 100% byte-for-byte and CRC32 parity against `mibz2::decode` and `mibz2::bwt::Segmented` on all blocks of all synthetic Open-regime corpora (`open_low_rn`, `open_mid_rn`, `open_dense_rn`, `open_low_rn_runts`, `keyed_r08`, `keyed_r13`), real repository corpora (`repo_docs_md`, `repo_src_rs`, `repo_frontier_json`), and guard corpora (`text_guard`, `runs_guard`, `random_guard`).
5. **Adversarial malformed-input parity:** Exact `ErrorKind` parity vs `mibz2::decode` across corrupt/truncated/CRC-bad/`BadOrigPtr`/`RunTooLong`/`BlockTooLong`/non-injective `seq_to_unseq` streams.

## 4. Frozen Measurement Protocol & Decision Rules

- **Instruments (local 2-vCPU Xeon VM diagnostic — explicitly NOT physical i9-10900K adoption):**
  1. Deterministic Valgrind Callgrind (`--cache-sim=yes`, i9-matched `32 KiB 8-way I1/D1`, both `256 KiB 4-way L2` and `2 MiB 16-way 8W-slice L3`), recording total `Ir`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, and stage breakdown (`Pass1`, `Induced`, `Wire`, `Walk`, `memset`).
  2. Paired interleaved CPU-time (`CLOCK_THREAD_CPUTIME_ID`) and wall-time (`n = 11` paired rounds, pinned `taskset -c 0`, randomized/alternating arm order per round, 1 unmeasured warmup round), reporting median ratio, 95% bootstrap CI (`2,000` resamples), win count, and `IQR/med` spread validity (`VALID` if CPU `IQR/med <= 0.15`).
  3. Measured across **BOTH** `default` (`opt-level=3`) and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) release builds, in **BOTH** `WARM` and `COLD64M` (64 MiB L3-eviction sweep between blocks/arms) regimes.
  4. Exact tracked per-worker peak scratch bytes (`endpoint + bands + spelling + edges + extra + inline + lens + arena`) and process `VmHWM`.
- **Rule 1 (Primary Gate vs `Ctrl_Shipped`):**
  - PASS requires Rule 0 100% PASS, tracked per-worker peak scratch `<= 1.00x Ctrl_Shipped` (`<= 80 KiB` walk arena, `0 B` extra endpoint heap), `2 MiB L3 DLmr <= 1.02x Ctrl_Shipped`, and disjointly faster paired CPU time (`CI_hi < 0.95`, `>= 5%` speedup) on `open_low_rn`, `open_mid_rn`, and `open_dense_rn` across BOTH `default` and `JCC-32B` builds in `WARM` and `COLD64M`.
  - PARTIAL PASS / SCOPED CONDITIONAL WIN if wins are disjoint on a well-defined subset of density regimes or cache/build cells, with exact causal attribution from Callgrind/disassembly.
- **Rule 2 (Architectural Showdown: Backward `OpenLF` vs Forward `Ctrl_Fwd_Sota`):**
  - Measure exact `OpenLF / Ctrl_Fwd_Sota` ratios across `open_low_rn`, `open_mid_rn`, `open_dense_rn`, `open_low_rn_runts`, `keyed_r08`, `keyed_r13` and identify the exact `m/n` / `r/n` crossover regime (`CI_hi < 0.98` win vs `CI_lo > 1.02` loss).
- **Rule 3 (Dense Real-Text Crossover & Guards):**
  - Compare `OpenLF + OverlaidAos6 + Decoupled` vs `Ctrl_Segmented` across real repository text blocks (`r/n ∈ [0.15, 0.35)`) and verify `<= 1.03x` on non-Open guards (`text_guard`, `runs_guard`, `random_guard`).

## 5. Finite Budget

- Hard wall-clock budget: complete investigation, confirm frozen Stage-3 results, open/integrate PR, and depart cleanly before `2026-12-02T21:15Z` (`<= 90` minutes from claim acquisition at `19:44Z`).
- Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
