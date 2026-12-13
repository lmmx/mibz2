# Frozen Experimental Protocol: `Action64` Unified Action Table + `RegFlat7` Register-Short Elimination + `MacroWindow` Phase-Boundary Decoupling

**Investigation:** `decoder-composition--action64-macrowindow-flat`  
**Mechanisms:** `open-action64-regflat7`, `open-macrowindow-phase-boundary`  
**Branch:** `research/action64-macrowindow-flat`  
**Base pin:** `origin/master` (`cfcee3797`)  
**Safety & Scope:** `#![forbid(unsafe_code)]`; zero edits to repository `src/`, public APIs, or defaults. All overlay binaries build in an isolated scratch directory under `target/action64-mw/`.

---

## 1. Frozen Research Questions & Hypotheses

Prior evidence (PRs #3070, #3072, #3073) and Seat D's physical intervention (`2026-12-12-1607-physical-issue.md`) established three interlocking facts:
1. Immediate flat spelling (`Flat`) cuts `Open Induce` `-30.1%`, but fails standalone on stock 4-lane `lanes::walk` (`+16.2%` walk regression, `F/U = 0.993..1.019`) because dropping all deduplication inflates `inline16` (`16.5 -> 28.7 KiB` mean, `62.3 KiB` max) and leaves `313 KiB` of scattered dead intermediates + undeduplicated `LONG` words in a `512 KiB` `spelling` tape, thrashing the `32 KiB` L1d and `256 KiB` L2 caches alongside `lanes::walk`'s `4 × 4 KiB` slabs.
2. Absorbing-sentinel 96-anchor touring (`Tour`) decouples Phase 1 (`edges` chase) from Phase 2 (sequential spelling), unlocking super-additive `Flat × Tour` CPU wins (`-6.1%..-9.0%` vs `C`, `-3.4%..-7.1%` vs unpatched `U`), **at the physical cost of `+2,168 KiB/worker` tour tape + `+416 KiB/worker` flat spelling (`+2.58 MiB/worker`, `+7.7%..+12.6%` RSS)** — while `Lean` (`L`, interleaved 64 B pages) missed its timing gate from 512 B strided replay, and PR #3073's `QD_8_4K_A64_Q128` (`Q = 128`) trailed stock 4-lane (`1.010x`) from frequent phase switching into `8 × 4 KiB` slabs (`32 KiB` = 100% L1d).
3. In public `BzReader::parallel(10)` (8 workers), the single serial scanner (`~314–336 ms` CPU) caps wall-time transfer once per-worker CPU drops below the scanner floor (`W* = Work / Scan`), whereas `decode_pooled` removes the serial scanner (`~50 ms` parallel discovery).

We test three interlocking architectural inventions:
- **`Action64` (Unified Self-Describing 64-Bit Action Word):** Replaces BOTH `inline16: Vec<[u8; 16]>` (`16 B/code`) and `lens: Vec<u8>` (`1 B/code`) with ONE `actions: Vec<u64>` (`8 B/code`, `-53%` table footprint, 1 register, 1 load per visit). Sign bit (`bit 63 == 0`) dispatches `<= 7 B` inline `u64` stores (`bits 56..63 = len`, `bits 0..56 = payload`); `bit 63 == 1` dispatches `>= 8 B` slice descriptors (`bits 0..32 = start`, `bits 32..63 = len`) into compacted, deduplicated, 16-byte-padded L2-resident `self.spelling` (with fixed 16-byte fast copy for `8..=16 B` words).
- **`RegFlat7` (Pure 64-Bit Register Short Elimination + Selective `>= 8 B` Dedup & Compaction):** During interval-exchange elimination (`Narrow64`/`Wide64` nodes living inside `edges`'s existing allocation), words of length `<= 7 B` stay purely in 64-bit registers (`px | (py << (8*lx))`, zero rule arena writes, zero byte-tape writes). Only `>= 8 B` intermediates touch a transient flat scratch buffer (`flat_scratch`), and at `seal()` ONLY `>= 8 B` bands are hash-deduplicated (using a `4096`-entry direct-mapped table in dead `edges` memory) and compacted into a dense L2-resident `self.spelling` (`<= 96 KiB` cap vs `Flat`'s `512 KiB`). Two short-word policies are tested: `RF0` (zero `<= 7 B` dedup) and `RF1` (single-multiply direct-mapped `u64` dedup in dead `edges` memory).
- **`MacroWindow<W, A, SLAB>` (Alternative Phase-Boundary Decoupling):** Separates pure 8-lane branchless absorbing-sentinel `edges` traversal (filling a fixed `8 * W * 2 B` = `8–64 KiB` window buffer over `W ∈ {512, 1024, 2048, 4096}` steps/lane) from lane-serialized sequential `Action64` spelling (one `SLAB`-byte buffer active in L1d per lane burst), flushing full `SLAB`-byte chunks to `out` with `A ∈ {16, 32}` anchors (`<= 96–192 KiB/worker` total bounded scratch, `1×` `edges` read, zero `2.22 MB` tape, zero `512 B` strided replay).

### Hypotheses
- **H1 (Standalone Flat Rescue on Stock 4-Lane `lanes::walk`):** Does `RegFlat7 + Action64` eliminate `Flat`'s `+16.2%` walk regression on stock 4-lane `lanes::walk` (`0 B` tour tape), beating both `C` and unpatched stock `U` on CPU with `<= 1.02×` RSS?
- **H2 (MacroWindow Phase-Boundary Transition):** Does scaling phase-decoupling horizon $W \in \{512, 1024, 2048, 4096\}$ (paired with `Action64 + RegFlat7`) bridge PR #3073's `QD` (`W=128`, `1.010x`) and `Tour` (`W=∞`, `2.22 MB`), capturing `>= 70%` of `FT`'s CPU gain over `U` at `<= 256 KiB/worker` walk+spelling scratch (`<= 1.03×` `bz_w3` RSS)?
- **H3 (Full Public Decoder Transfer & Scanner-Budget Lens):** Do the winning constructions retain their CPU and RSS advantages across `seq`, public `BzReader` (`w1..w3`), and `decode_pooled` (`w1..w3`), and what is their implied `W* = Work/Scan` shift under Seat D's physical readback?

---

## 2. Exactness & Safety Gate (Mandatory Pre-Timing Gate)

Every arm MUST pass before any timing measurement:
1. `#![forbid(unsafe_code)]` on all overlay modules; `git status` confirms zero edits to repository `src/`.
2. `test_edge`: 100% byte-exact output on 12 valid synthetic/adversarial streams (empty, 1B, single-run, alternating, Fibonacci 500k, long periodic mixed levels 1 & 9 crossing 4 KiB slabs, doubling 880k, random 300k, all-256-byte, multi-stream, boundary lengths `7/8/15/16/17`) and 100% `Ok/Err` parity on 45 damaged/truncated/bit-flipped streams across `seq`, `bz_w2`, and `pool_w2`.
3. Full pinned Wikidata `×4` (`838,800,784` B, `1,724` blocks, `932` Open admissions, `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, single-copy Python `bz2.decompress` reference SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, ordered little-endian `u64` fold `2207528678264994632`) byte-for-byte parity across every arm and route.
4. Isolated `cargo test --lib open::` passes cleanly on the overlaid scratch crate.

---

## 3. Staged Experimental Design & Finite Budget

- **Host:** 2-vCPU Intel Xeon @ 2.30 GHz (AVX2, BMI2, PCLMULQDQ; L1d 32 KiB, L2 256 KiB, L3 45 MiB), Rust `1.99.1`, `-Copt-level=3 -Ccodegen-units=1 -Clto=fat`, `--cfg feature="pooled-division"`.
- **Stage 0 (Exact Structural Census, `x1`, 233 Open blocks):** Exact length histogram (`len = 1`, `2..=7`, `8..=16`, `>= 17`) for bands, distinct codes, and `26.57M` walk visits; exact peak capacities of `flat_scratch`, `self.spelling`, `actions`, `MacroWindow`, and `Tour`.
- **Stage 1 (Matched `Seq` Screen, 5 balanced randomized rounds on Wikidata `×4`):** Independent unpatched stock `U`, same-binary control `C`, reference `FT` (`Flat + Tour`), and overlay arms covering `RegFlat7` (`RF0`, `RF1`) × `{lanes::walk, MacroWindow(W ∈ {512, 1024, 2048, 4096}, A ∈ {16, 32}), Tour}`. Primary metric on shared 2-vCPU VM: paired nanosecond `schedstat` CPU (`main_run_ns`) + `os.wait4` process CPU + `VmHWM` peak RSS + per-worker peak heap capacities.
- **Stage 2 (7-Route Public Decoder Confirmation, 7 balanced randomized rounds on Wikidata `×4` + quiet 3-rep stage & per-thread `schedstat` dissection):** Top Stage 1 arms alongside `U`, `C`, and `FT` across `seq`, `bz_w1`, `bz_w2`, `bz_w3`, `pool_w1`, `pool_w2`, `pool_w3`.

---

## 4. Frozen Decision Rules

- **H1 PASS:** `R0_L` or `R1_L` achieves `<= 0.970` median paired `schedstat` CPU vs both `C` and `U` on `seq`, `<= 0.975` parallel worker CPU on `bz_w2`/`pool_w2`, `0 B` tour tape, and `RSS/C <= 1.020`.
- **H2 PASS:** Best `MacroWindow` arm achieves `<= 0.950` median paired CPU vs both `C` and `U` across `seq` and `w2/w3` worker CPU, retains `>= 70%` of `FT`'s CPU reduction over `U`, and keeps walk+spelling scratch `<= 256 KiB/worker` (`bz_w3` `RSS/C <= 1.030` vs `FT`'s `1.077`).
- **H3 / Hardware-Gate Disposition:** VM results are diagnostic only and never constitute an i9 speed claim. No physical i9 run is queued from this investigation unless H1 or H2 passes cleanly with a clear Seat D scanner-budget rationale; otherwise record exact findings and scoped disposition without modifying production `src/`.
