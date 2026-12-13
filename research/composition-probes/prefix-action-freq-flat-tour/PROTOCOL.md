# Protocol: Inline-3 Prefix-Subsumption Action-Sharing Flat Spelling with Frequency-Ranked Packed Paged Tour vs L1 Micro-Slab Quantum-Decoupled Evaluation

- **Investigation:** `decoder-composition--prefix-action-freq-flat-tour`
- **Mechanisms:** `inline3-prefix-action-freq-flat`, `freq-ranked-byte-tour-vs-l1-micro-slab-qd`
- **Base pin:** `origin/master` `ece864ec2f2e1cb136b04d94f495bb9ad0d90455`
- **Corpus:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 Open blocks, 209,700,196 decoded bytes; independent Python `bz2` reference SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`), evaluated at `×4` resident (`1,724` blocks, `932` Open blocks, `838,800,784` decoded bytes, ordered little-endian `u64` fold `2207528678264994632`).
- **Safety & Isolation:** `#![forbid(unsafe_code)]` across all new modules and drivers; zero modifications to repository `src/`. All overlays build in `target/prefix-action-tour/` with `rustc 1.99.1`, `-Copt-level=3 -Ccodegen-units=1 -Clto=fat`, `--cfg feature="pooled-division"`.

## Question

Can **Inline-3 register-concatenation Flat elimination** (`Inline3Flat`) with **selective `LONG`-compacted deduplication** (`~28.7 KiB` avg / `58.2 KiB` max) and **Prefix-Subsumption 16-byte Action Sharing** (merging short words $u$ that are prefixes of longer short words $v$ into $v$'s 16-byte slot via `(slot_id << 4) | len`, collapsing `inline16` to `6.3 KiB` avg / `10.1 KiB` max and eliminating `widths[]` lookups), composed with either:
1. **Zero-Tape L1-Resident Micro-Slab Quantum-Decoupled 8-Lane Absorbing-Sentinel (`PA_MS`, `<= 40 KiB` walk scratch)**,
2. **Flat-Paged `u16` Action Tour (`PA_PT`, replacing 96 `Vec<u16>` `2.22 MB` with a single `~460 KiB` flat page pool storing `(slot_id << 4) | len` directly)**, or
3. **Exact Permutation-Cycle Frequency-Ranked 1B/2B Packed Paged Tour (`PA_FB`, promoting top-240 short words to `3.75 KiB` `HotEntry` with `len` embedded in byte 15, branchless Phase-1 1B/2B packing into a `~124 KiB` avg / `250 KiB` max L2-resident flat byte page pool)**,

preserve or exceed `FT` (`Flat + Tour`)'s CPU wins over unmodified stock `S` while cutting per-worker `Tour + Flat` memory overhead by `>= 5×` (keeping 8-worker `BzReader` RSS `<= 1.04× C` and `decode_pooled` RSS `<= 1.06× C`), and how do these mechanisms transfer inside the actual public `BzReader` (at `w1..w3, w8` and `slots = 2*W, 4*W`) vs `seq` and `decode_pooled`?

## Arms

| Arm | Induction / Dictionary | Walk / Emission | Per-Worker Walk Scratch |
|---|---|---|---|
| `S` | Unpatched stock `origin/master` (separate clean binary) | Stock 4-lane `lanes.rs` (`4 × 4 KiB` slabs) | `<= 80 KiB` |
| `C` | Stock `ExprStore` + `Dictionary` (same-binary overlay control) | Stock 4-lane `lanes.rs` | `<= 80 KiB` |
| `FT` | Raw `Flat` (`512 KiB` tape, no dedup) | 96-anchor 8-lane `Tour` (`96 Vec<u16>`) | `~2,168 KiB` + `512 KiB` tape |
| `PA_MS` | `Inline3Flat` + `u32` (2..4 B) dedup + `LONG` compact dedup + 256-bucket Prefix-Subsumption (`6.3 KiB` avg slots) | **Zero-tape** 8-lane absorbing-sentinel `MicroSlabQD` (`8 × 1 KiB` / `2 KiB` slabs, `Q = 64` stack batch, `(slot_id << 4) | len`) | `<= 40 KiB` + lazy `work_tape` + `64 KiB` `long` |
| `PA_PT` | Same `Inline3Flat` + `LONG` compact + Prefix-Subsumption | **Flat-paged `u16` Action Tour** (`PAGE = 128` `u16`s, `(slot_id << 4) | len`, zero `widths[]`, single-pass linear `out`) | `~460 KiB` flat pool (exact `m` bound) |
| `PA_FB` | Same `Inline3Flat` + `LONG` compact + **Exact Cycle-Frequency Top-240 Hot-Prefix (`3.75 KiB` `HotEntry`)** + Prefix-Subsumption cold | **L2-Resident Frequency-Ranked 1B/2B Packed Paged Tour** (`PAGE = 256 B`, branchless Phase-1 packer, single-pass linear `out`) | `~250 KiB` flat pool (`124 KiB` avg live, `< 256 KiB` L2) |

*(Note: during screening we may compare `PA_MS` at `SLAB = 1 KiB` vs `2 KiB` and `PA_FB` at `HOT = 240` vs `224` and keep all raw results append-only in this investigation record.)*

## Exactness & Safety Gate (Pre-Timing Requirement)

Before any timed benchmark is trusted:
1. `test_edge`: 100% byte-exact output on 11 diverse valid streams (empty, 1-byte, single-run, alternating, Fibonacci 500k, long periodic mixed levels 1 & 9 crossing slabs, doubling 880k, random 300k, all-256-byte including NUL bytes for `u128` prefix-subsumption edge cases, multi-stream) AND 100% Ok/Err parity on 45+ truncated/corrupted/bit-flipped malformed streams across `C`, `FT`, `PA_MS`, `PA_PT`, `PA_FB` on `seq`, `bz_w2`, `pool_w2`.
2. Full Wikidata `×4` byte-for-byte parity (`838,800,784` bytes, fold `2207528678264994632`) against independent Python `bz2` reference across ALL 6 arms and `seq`, `bz_w2`, `pool_w2` (`18/18` full decodes = `15.1 GB` verified byte-for-byte).
3. Exact engagement invariants: `932/932` Open admissions, `0` fallbacks/overflows on valid Wikidata blocks.

## Benchmark Design & Finite Budget

- **Primary metric (shared 2-vCPU Xeon VM):** Steal-immune paired process CPU (`rusage` `utime + stime` in ms and exact nanosecond `/proc/thread-self/schedstat` in `diag` builds) + Peak RSS (`ru_maxrss` KiB) + `minflt` + per-worker retained buffer capacities (`tour_cap`, `spelling_cap`, `work_tape_cap`, `inline_cap`). Paired wall medians and order statistics are also reported, noting hypervisor contention where present.
- **Stage 1 (Quick Screen + Tuning on `seq` & `bz_w2` & `pool_w2`, 3 balanced randomized rounds):** Screen `S`, `C`, `FT`, `PA_MS` (`1K`/`2K`), `PA_PT`, `PA_FB` to verify engagement, RSS reduction, and CPU competitiveness.
- **Stage 2 (Full Confirmation Grid, 5 balanced randomized rounds across 7 routes: `seq`, `bz_w1`, `bz_w2`, `bz_w3`, `bz_w8`, `pool_w2`, `pool_w8` + `BzReader` `slots = 2*W` check at `bz_w8`):** Complete paired CPU, wall, RSS, `minflt`, and capacity tables.
- **Stage 3 (Stage-by-Stage & Per-Thread `schedstat` Dissection, 3 rounds):** Attribute exact ns to `Pass1`, `Induce` (broken into `Elim`, `Seal`, `Prefix/Freq`), `Wire`, `Walk` (`Phase1` vs `Phase2`), `Scanner`, `Workers`, and `RLE1+CRC`.

## Frozen Decision Rules

- **R1 (Zero-Tape `PA_MS` Rescue Gate):** `PA_MS` PASSES as a zero-tape rescue of `Flat` if it achieves `PA_MS / S <= 0.960` paired process CPU on `seq` and `bz_w2`/`pool_w2` (`>= 4/5` wins) with walk scratch `<= 48 KiB` and `BzReader` `w8` RSS `<= 1.03× C`. Otherwise `PA_MS` is a scoped negative result (proving eliminating `lanes.rs`'s 3× `out` slab-permute-shift traffic is necessary even when L1d dictionary contention is eliminated).
- **R2 (Compact Action/Freq Tour Gate — `PA_PT` and `PA_FB`):** An arm PASSES as a physical-cost-reduced successor to `FT` if it achieves:
  1. Paired process CPU `<= 1.01× FT` (retaining `>= 90%` of `FT`'s CPU saving over `S`, with `arm / S <= 0.945` and `5/5` wins on `seq` and `pool_w2`/`bz_w2`), AND
  2. Per-worker tour tape capacity cut by `>= 4.5×` vs `FT` (`<= 500 KiB` for `PA_PT`, `<= 280 KiB` for `PA_FB`), AND
  3. 8-worker `BzReader` peak RSS `<= 1.05× C` (below the `1.08×` i9 gate that killed `T`/`FT`, and even lower with `slots = 2*W`).
- **R3 (Public `BzReader` Regime Honesty):** Report exact `BzReader` serial-scanner `W*` crossover and `slots = 2*W` vs `4*W` behavior alongside `decode_pooled` without claiming VM wall speedups as i9 production results. No production `src/` edits or i9 dispatch from this probe unless explicitly warranted by a clear pass and separate adoption step.
