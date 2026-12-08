# Protocol: Emitter × Word-Representation Interaction Behind PackedWord16's Physical i9 Transfer (#2424) vs Shipped OpenCells STOP (#2457)

**Investigation:** `decoder-composition--packed-word-emitter-interaction`
**Frozen:** 2026-12-04 (prior to any measured comparison)
**Source base:** `origin/master` (`15b8d1b3`)
**Mechanisms:** `packed-word-emitter-interaction-factorial`, `decoupled-packed-leaf-dropin-emitter`

## 1. Question & Physical Motivation

Two physical/CI measurements from 3 December 2026 establish an apparent paradox:
- **#2424 (`packed-word-physical-screen`, physical i9-10900K, `TRANSFERS`, bundle `3a2243ce`):** `PackedWord16` inside `#2396`'s decoupled cycle-tape pure-leaf emitter beat its matched split-`lens` control on Wikidata x4 by **+7.779% (1T)**, **+4.794% (4T)**, **+2.560% (8T)**, and **+2.054% (12T)** with `text` neutral, `records` winning, 0 guard harm, and `+0.140%` max RSS.
- **#2457 (`packed-word16-production-port`, CI EPYC 9V74, `STOP`, head `8c8d26e3`):** Porting `PackedWord16` *alone* into shipped `src/open/` (`lanes.rs` coupled 4-lane forward walk) measured **0.0%** (`+0.2/-0.1/+0.1%` at 1/2/4T; forced Open 1T `1.006 [0.999, 1.013]`).

Meanwhile, **#2414 (`rle-certified-packed-direct-out`)** found via Callgrind that `>=16 B` `LONG` word spills into `libc::memcpy` cause **54% of all branch mispredicts** and **81–86% of indirect calls** in `#2391`/`#2396` spellers, and proposed `PackedWord32` + zero-`memcpy` inline-32B-chunk `LONG` (whose physical screen `#2459` went `VOID` solely on `onebyte/8` A/A noise).

**Core Question:**
1. *Mechanistic decomposition:* Why does `PackedWord16` gain `+7.8%` inside a decoupled pure-leaf speller yet `0.0%` inside shipped `src/open/lanes.rs`? Quantify the exact 3 × 4 factorial interaction between emitter architecture and word representation on the **exact shipped `OpenCells` contract**.
2. *Drop-in capability:* Keeping **100% identical** shipped `OpenCells` construction (`OutQ16`, `endpoint.rs` induced elimination, `wire_fwd_edges`), exact admission (`OpenCells::cap` + `within_cap` in `[0.15, 0.21)` + `invert_in_place` delegation to `Segmented`), `#![forbid(unsafe_code)]`, and shipped `BzReader::parallel_lazy_as` / `parallel_workers_with` scheduling, does any `(Emitter, WordRep)` composition beat shipped `OpenCells` end-to-end on real SHA-256-pinned `wikidata.bz2` with zero `text`/guard regressions?

## 2. Hypotheses (Frozen Pre-Data)

- **H1 (Coupled-walk latency masking + len==16 spill):** Inside shipped coupled 4-lane `lanes.rs` (`E0_coupled4`, `K=4, S=16`), 4-way random `edges[j[i]]` loads stall on L2/L3 latency, masking L1d-resident `lens[code]` loads; meanwhile `PackedWord16` pushes exact `len==16` words into `LONG` (`libc::memcpy` inside `run<4>`), yielding neutral/slightly negative `E0_W1 / E0_W0 ≈ 1.00x`.
- **H2 (Decoupled pure-leaf exposure):** Decoupling `edges` chase (`K=8` or `K=8->4`, `S=32`) from pure-leaf word spelling removes `edges` misses from the spelling loop, putting word-table loads and `LONG` `libc::memcpy` branches on the critical path. Therefore `(E1_W1 / E1_W0)` and `(E2_W1 / E2_W0)` will show a strict negative (faster) interaction absent in `E0`, and `W2_packed16_cl` / `W3_packed32_cl` (eliminating `libc::memcpy` and `16..=31 B` `LONG` branches) will widen the gain further.
- **H3 (Out-buffer rewrite elimination vs tape footprint):** Full cycle-tape decoupled emission (`E2_tape8`, flat `u16` cycle tape + in-order direct-to-`out` sequential pure-leaf spelling) eliminates slab copies, in-place chunk permutation, and backward tail shifts (~3× `out` traffic in `E0`/`E1`), at `~250–380 KiB/worker` reusable `Vec<u16>` tape scratch. Bounded-arena chunked decoupled emission (`E1_chunk8`, `<= 80 KiB` arena, `0 B` extra heap) isolates the pure chase/spell decoupling gain without tape memory.

## 3. Experimental Matrix (13 Arms, `#![forbid(unsafe_code)]`)

All 12 factorial arms share verbatim shipped `OpenCells` admission (`OpenCells::cap`, `within_cap`, `invert_in_place` forwarding to `Segmented`), `OutQ16` Pass 1, shipped `endpoint.rs` induced elimination (direct word-table emission with no second-pass conversion), and `wire_fwd_edges`.

- **Verbatim control:** `S0_shipped` = unmodified `mibz2::bwt::OpenCells`.
- **Factor A (Emitter Architecture):**
  - `E0_coupled4`: Shipped coupled 4-lane walk (`K=4, S=16, SLAB=4096`, `<= 80 KiB` arena, chunk permute + backward tail shift).
  - `E1_chunk8`: Bounded-arena chunked decoupled walk (`K=8` chase into `8×128` `u16` L1d buffer + pure-leaf slab speller, `S=32, SLAB=2048`, `<= 80 KiB` arena, `0 B` extra heap vs `E0`).
  - `E2_tape8`: Cycle-tape decoupled walk (`K=8->4` two-tier chase over `S=32` anchors into flat `u16` cycle tape + in-order direct-to-`out` sequential pure-leaf speller with `+32 B` tail pad; zero slab copy, zero chunk permute, zero backward tail shift).
- **Factor B (Word Representation & LONG Handling, directly emitted in `endpoint.rs`):**
  - `W0_split16`: Shipped `inline16: Vec<[u8; 16]>` + `lens: Vec<u8>` (`1..=16` inline, `LONG=255` -> `copy_from_slice`).
  - `W1_packed16`: `PackedWord16` (`[u8; 16]`, byte 15 = `1..=15` or `LONG=255`; `lens` removed; exact `len==16` spills to `spelling` -> `copy_from_slice`).
  - `W2_packed16_cl`: `PackedWord16` + zero-`memcpy` inline 32B-chunk `LONG` (`spelling` padded `+32 B` once/block; non-crossing `LONG` copied in 32-byte fixed chunks inside leaf).
  - `W3_packed32_cl`: Direct-emitted `PackedWord32` (`[u8; 32]`, byte 31 = `1..=31` or `LONG=255`; `lens` and `words16` removed; `16..=31 B` words stored directly without writing to `spelling`) + zero-`memcpy` inline 32B-chunk `LONG`.

All arms fall back cleanly to exact single-cursor forward emission when `!fits` (e.g., `wide`, `m < MIN_ROWS`, or `words > 65536` for `u16` tape) or multi-cycle/periodic blocks (using `repeat(n, out)` identically to `lanes.rs`).

## 4. Mandatory Rule 0 (Correctness, Safety, Route Parity)

Every arm must pass before timing:
1. `#![forbid(unsafe_code)]` across the entire probe crate; `cargo clippy --release --all-targets -- -D warnings` clean.
2. **100% SHA-256 & byte-length parity** against C `libbzip2` (`python3 bz2`) across:
   - Real SHA-256-pinned `wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209.7 MB decoded) at `1W` and `2T`;
   - All 6 `ab gen --scale 4` guards (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`) at `1W` and `2T`;
   - Unit/adversarial tests covering exact `len == 15, 16, 17, 31, 32, 33` words, slab-boundary crossing LONG words, multi-cycle/periodic blocks (`repeat`), small `m < 256` blocks, and malformed-input `ErrorKind` parity (`BadMagic`, `CorruptCrc`, `BadOrigPtr`, `UnexpectedEof`, etc.) vs shipped `BzReader`.
3. **100% exact route parity:** every arm must match `S0_shipped`'s exact `(open_blocks, fallback_blocks)` counts on `wikidata.bz2` (233 Open / 198 fallback) and all 6 guards (`text`: 0 Open; `runs`: 0 Open).

## 5. Measurement Plan & Frozen Decision Rules

### Stage 1: Deterministic Mechanistic Attribution
- **Valgrind Callgrind** (`--cache-sim=yes --branch-sim=yes`, `D1=32768,8,64`, `LL=262144,8,64` [L2 256K] and `LL=2097152,16,64` [L3 2M]) on real Wikidata subset `wikidata_w00_02.bz2` (first 3 Wikimedia windows, 105 blocks, 52.2 MB decoded) across all 13 arms: total and walk-exclusive `Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`, `Bi`.
- **Static audits:** exact per-worker `scratch_bytes` (peak over `wikidata.bz2`) and `objdump` hot-loop instruction / `rsp`-spill / `vzeroupper` counts.

### Stage 2: Paid End-to-End Timing (2-vCPU Haswell VM Diagnostic — NOT i9 Qualification)
- **Builds:** Both `default` (`cargo build --release`) and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`).
- **Harness:** `BzReader::parallel_workers_with::<I>(..., 1, 4, Kernels::detect())` (1W lazy worker, identical to `#2433` 1W cell) and `BzReader::parallel_lazy_as::<I>(..., 2)` (2T), pinned CPU 0 for 1W, measuring steal-free `CLOCK_THREAD_CPUTIME_ID` (and wall + `VmHWM` peak RSS), with explicit 64 MiB L3 cold-cache flush (`COLD64M`) before each decode, `n = 9` alternating paired rounds per cell.
- **Corpora:** Full real `wikidata.bz2` (all 431 blocks, 209.7 MB decoded) + all 6 `ab gen --scale 4` guards (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`).
- **Statistics:** Paired log-ratio Student-t 95% CI (`candidate / control`), plus round win count (`k/n`) and arm spread (`IQR / median`).

### Frozen Decision Rules
1. **Interaction diagnosis:** Report exact `3 × 4` ratio matrices `(W_j / W_0)` within each `E_i` and `(E_i / E_0)` within each `W_j` for Callgrind `Ir`/`Bcm`/`Bi`/`DLmr`/`DLmw` and `JCC-32B` `COLD64M` CPU. Confirm or refute H1–H3 directly.
2. **Physical i9 preparation bar:** Prepare a self-contained schema-2 cooperative physical i9 experiment harness + plan inside this investigation directory ONLY if at least one candidate arm satisfies ALL of:
   - Rule 0 100% PASS (zero unsafe, 100% SHA-256 & malformed & route parity);
   - Disjoint win over **both** `S0_shipped` and `E0_W0` on real `wikidata.bz2` 1W `COLD64M` CPU across **both** `default` and `JCC-32B` builds (`CI_hi < 0.970`, i.e., `>= 3.0%` full-decoder gain including serial scan);
   - Zero guard regression on `text` and all 5 other guards (`GM <= 1.010` or `CI_lo <= 1.000` on both builds);
   - Explicit RSS accounting (`E1_*`: `<= 1.010×` `S0_shipped`; `E2_*`: measured and reported alongside zero-extra-RSS `E1_*`).
3. **Budget:** Single bounded investigation (<= 2.5 h inside 3 h lease). No edits to root `src/`, `bench/workstation-queue.txt`, or `bench/cooperative/`. All VM timings labelled strictly diagnostic; physical i9 transfer remains `UNKNOWN` until measured on the i9-10900K.
