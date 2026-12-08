# Frozen Investigation Protocol: `decoder-composition--a6b-selective-intern-and-overlay-compose`

- **Investigation ID:** `decoder-composition--a6b-selective-intern-and-overlay-compose`
- **Programme:** `decoder-composition`
- **Mechanism ID:** `a6b-selective-intern-zero-hash-overlay`
- **Base pin (`origin/master`):** `15b8d1b3` (drawn-on refs at `cf19d5d6`)
- **Safety contract:** `#![forbid(unsafe_code)]` across 100% of decoder library modules (`unsafe` confined strictly to POSIX `clock_gettime` in the benchmark CLI harness `src/main.rs`). Zero edits to production `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

---

## 1. Research Question (Informed by Dec 3 Physical i9 Evidence)

Physical Core i9-10900K evidence establishes two complementary facts:
1. **`#1795` (`a6b-overlay-dict-rescue`, `origin/evidence 811ca233`)** proved that replacing shipped `src/open/endpoint.rs`'s `Narrow`/`Wide` induction and 24 KiB dictionary with an overlaid 32-byte AoS + per-character disjoint L1d dict + O(1) sampled long hash cuts physical i9 wall by **`-3.91%` (lazy 1T), `-3.33%` (4T), `-3.41%` (6T), `-2.91%` CPU (8T), `-1.82%` (10T)** at `1.005x` RSS (`0 B` extra heap, `#![forbid(unsafe_code)]`), failing only a flat `<= 1.010` guard point bar on zero-Open-block cells.
2. **`#2422` (`composition-i9-transfer-screen`, `origin/evidence 1d0747fb`)** proved `#2391` zero-handover Forward Dense-Anchor transfers on physical i9 (`-17.9%` vs shipped at 1T, `-6.9%` at 4T), and **`#2440` (`zero-outq-forward-dense-anchor`)** eliminated `1.55 GB` of dead `OutQ16` `memset(0)` on Wikidata ×4 (`V6_priv_hot_outq` / `V6c_out_nomemset`), leaving `A6b` (`endpoint::induced`, currently 24-byte `OverlaidAos6` with `24 KiB` per-block `pairs+contents` `.fill(0)` and `256`-iter `begin_inline` rebuild) as a major unoptimized ~20–25% share of paid worker execution.

**Question:**
On real pinned `wikidata.bz2` (431 blocks, 209.7 MB) and the full guard panel (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`):
1. What is the exact empirical word-duplication, `pairs`-hit, `contents`-hit, word-length, empty-join, and equal-width induction anatomy of `A6b` on real Wikidata Open blocks?
2. Does replacing `A6b`'s full 24 KiB hash-table interning (`pairs` + `contents`) and `Aos6` induction loop with:
   - **M1 (`ZeroHash`):** zero-hash direct word emission (with automatic `wide`-overflow guard) + persistent `0..256` literal table (`truncate(256)`),
   - **M2 (`PerChTinyDict` / `SelectiveShort` / `DigramDirect`):** stack-resident generation-stamped per-byte L1d dictionary (`512 B`–`1 KiB`, zero `24 KiB` `.fill(0)`, zero `pairs`), testing full interning vs short-only (`len < 16`, skipping `LONG` hash/compare) vs direct 2-byte digram table,
   - **M3 (`ElimHotCache`):** direct-replace-in-list0 on `aw == bw`, register-cached surviving tail `(x, y)` across steps, and hoisted empty-join fast path,
   - **M4 (`Aos8Inline7`):** 32-byte half-cache-line-aligned overlaid node with inline-7 `u64` word payload stored inside the node (eliminating `rules` writes/reads for all `<= 7`-byte words),
   cut paid end-to-end `A6a + A6b + A6c + A7 + A9` CPU, wall, and deterministic Callgrind `Ir`/`Bcm`/`D1m`/`L2`/`L3` misses inside **both** zero-handover Forward Dense-Anchor (`#2391`/`#2440` `V6_priv_hot_outq` & `V6c_out_nomemset`) **and** shipped `OpenCells` (`BzReader::parallel_lazy_as`), without degrading `A7` L1d/L2 locality, worker heap (`<= 1.01x`), or non-Open guards?

---

## 2. Exact Output, Error & Invariant Contract (Rule 0 — Mandatory)

Every candidate arm must satisfy ALL of the following before any timing is treated as valid:
1. **Bit-exact decoded bytes & CRC32** against `mibz2::BzReader::new` on:
   - Real pinned `wikidata.bz2` (431 blocks, compressed SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
   - All 6 pinned `examples/ab gen ... 4` corpora (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`).
   - Builtin synthetic + adversarial stress suite (spirals with `widest > 32_768`, blocks with `ns` forcing `grow()`, 1-byte/empty-gap strips, multistream concat, and `gen` wrap).
2. **Exact malformed-input `ErrorKind` parity** against `mibz2::BzReader` across all malformed cases (truncated stream, bad stream/block magic, bad block/stream CRC, invalid `orig_ptr`, selector/table overrun, RLE1 overflow) on both sequential and parallel engines.
3. **Zero `unsafe` in decoder library** (`#![forbid(unsafe_code)]`), clean `cargo clippy --release --all-targets -- -D warnings`, clean `cargo test --release`.
4. **Non-`wide` invariant preservation:** any `ZeroHash` or selective-intern policy MUST preserve `wide == false` on every block where the control has `wide == false` (via an exact budget guard `lens.len() + rem_bands <= max_non_wide`), never silently degrading `A6c`/`A7` into `extra: Vec<u32>`.

---

## 3. Controls, Arms & Staged Plan

### Matched Controls
- **`C0_ship`:** Shipped `mibz2::BzReader` (default pipeline / `OpenCells`).
- **`C1_zh_aos6`:** Zero-handover Forward Dense-Anchor (`#2391` `V2_a32_k12_dual2inl` + `#2440` `V6_priv_hot_outq` / `V6c_out_nomemset` zero-memset `OutQ16`) with unmodified `OverlaidAos6` (`24 KiB` `pairs+contents`, `begin_inline` rebuild).
- **`C1_ship_open`:** Shipped `BzReader::parallel_workers_with::<OpenCells>(1, 4)` (1-worker lazy OpenCells baseline for direct `#1795`-comparable `InverseBwt` adapter testing).

### Staged Execution
- **Stage 0 (Census & Exact Anatomy):** Instrument `OverlaidAos6` on all 233 real Wikidata Open blocks to measure exact: `bands`, `literal_bands`, `non_lit_bands`, `pairs` hits, `contents` hits, `unique_words` vs `non_lit_bands` by length bucket (`2`, `3..7`, `8..15`, `>= 16 LONG`), `total_spelling_bytes` vs `dedup_spelling_bytes`, `join` counts (`empty`, `aw == bw`, `aw < bw`, `aw > bw`, `len <= 7`, `len 8..15`, `len >= 16`), and per-stage Callgrind `Ir`/`Bcm`/`D1m`/`L2`/`L3` breakdown of `C1_zh_aos6`.
- **Stage 1 (Ablation Matrix on Real Pinned `wikidata.bz2`):** Implement and verify M1 (`ZeroHash`), M2a (`PerCh128Full`), M2b (`PerCh128ShortOnly`), M2c (`DigramDirect`), M3 (`ElimHotCache`), and M4 (`Aos8Inline7`) cleanly as composable policies inside `endpoint_exp.rs`, measure paired 1T `WARM` and `COLD64M` CPU + wall in both `default` and `JCC-32B` builds (`n = 7` rotating paired rounds), plus deterministic Valgrind Callgrind (`L2=256K` and `L3=2M` 8W i9-slice) measuring BOTH `A6b` build cost AND `A7` walk/spelling cache-miss impact!
- **Stage 2 (Joint Composition + Dual-Host Validation):** Compose the winning `A6b` mechanisms (and discard any regressing lever), validate end-to-end in:
  1. Zero-handover `V6_priv_hot_outq` and `V6c_out_nomemset` (1T `COLD64M`, `1t_cold16`, and `par2` overlapping pool) on `wikidata.bz2` + `text` + all 5 guards (`default` & `JCC-32B`, `n = 9` paired rounds for confirmation),
  2. Shipped `BzReader::parallel_workers_with::<OptOpenCells>` (1W lazy OpenCells adapter, comparing directly against shipped `OpenCells` on `wikidata.bz2` + `text` + guards so the result directly informs `a6b-overlay-dict-route-scoped-rescue` as well!).

---

## 4. Frozen Decision Rules & Finite Budget

- **Hardware honesty (`PERFORMANCE-POLICY.md §2c` & `#2397`):** All local timings are 2-vCPU Haswell Xeon VM diagnostics (`CLOCK_THREAD_CPUTIME_ID` / `CLOCK_PROCESS_CPUTIME_ID` reported alongside elapsed `CLOCK_MONOTONIC` wall with paired bootstrap 95% CIs, IQR/median, and round win counts) plus deterministic Valgrind Callgrind (`Ir`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`). No VM timing is claimed as physical i9-10900K wall proof.
- **Keep / Advance bar (Stage 2 confirmation vs `C1_zh_aos6` on real pinned `wikidata.bz2`):**
  - Rule 0 (exactness + zero-unsafe + non-`wide` preservation) passes 100%.
  - Worker scratch heap `<= 1.01x` control (`0 B` extra steady-state heap preferred).
  - Real pinned `wikidata.bz2` 1T `COLD64M` paired CPU ratio CI upper `< 0.980` (`>= 2.0%` whole-decoder gain on BOTH `default` and `JCC-32B`), with deterministic Callgrind `Ir` lower and `L3_2M` `DLmr + DLmw` not regressing `> +1.0%` (verifying `A7` locality is intact).
  - Guard panel (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`): zero disjoint regressions (`CI_lo <= 1.015` on every non-Open guard).
  - **Otherwise:** record an honest scoped obstruction / partial disposition naming the exact causal mechanism (e.g., `A7` L1d miss increase outweighing `A6b` hash savings) with all raw tables preserved.
- **Finite compute/effort budget:** <= 3 hours wall time in this session, <= 12 candidate variants total across Stages 1–2, single bounded crate under `research/composition-probes/a6b-selective-intern-and-overlay-compose/`. No physical i9 queue edits under this investigation; if Stage 2 passes, specify the exact minimal physical i9 cooperative verification plan (`bench/cooperative/LIFECYCLE.md` schema 2) as the next eligible action.
