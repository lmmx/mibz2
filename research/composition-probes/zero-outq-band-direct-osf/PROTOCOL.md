# Protocol: `zero-outq-band-direct-osf`

**Investigation:** `decoder-composition--zero-outq-band-direct-osf`  
**Mechanism:** `zero-outq-interval-band-wire-multilane-spell`  
**Base pin:** `b3770017298f3418def43242cd04c4d6223c5206` (`origin/master`)  
**Frozen:** 2026-12-15 (pre-data, prior to implementing or timing any candidate mechanism)

---

## 1. Research Question

Can two orthogonal mathematical and architectural transformations of shipped OSF (`out-scratch-flat`) substantially reduce Open's construction, wiring, physical page-touch, and final spelling costs without new persistent worker scratch?

1. **Upstream (`M1` + `M2` — Zero-OutQ Direct Interval-Cursor Wiring & Zero-Zero-Fill Output Lifetime):**
   In shipped OSF, Pass 1 (`construct_first_slot8`) eagerly expands every thin run `(a, w)` into `w` individual `u16` low-ranks via 32-byte `write_iota16` stores scattered across 256 2-KiB-aligned chunks inside `out`, after zero-filling `out` to `n + 16` (`out.resize(n + INLINE, 0)`), and Pass 3 (`wire_fwd_edges`) reads all `2m` bytes back to write `edges[0..m]`.
   Phase-0 anatomy census on canonical `wikidata.bz2` (233 Open blocks, `14.42M` thin runs, `26.57M` retained rows, `827,858` bands) establishes:
   - `75.3%` of thin runs have `w == 1` (`86.4%` have `w <= 2`).
   - Only `5.08%` of thin runs (`731,800 / 14,415,941`) cross a band boundary.
   - `pass1 + wire + resize` takes `98.92 + 33.71 + 8.97 = 141.60 ms` (`28.9%` of Open's `490.35 ms` in 1W borrowed pool; even larger on fresh-`Vec` whole-output).
   - `FlatSlice` peaks at only `138.2 KiB` avg (`306.1 KiB` max), never needing the `900 KiB` zero-fill.

   **Hypothesis M1:** Replacing `OutQ16` + `wire_fwd_edges` with a strip-only Pass 1 (zero writes to `out`) followed by direct interval-cursor band wiring from `records` straight into `edges` (`cur[a] = { dst, rem, pack, bi }`, 4 KiB L1d-hot) eliminates `OutQ16` construction, 2-KiB power-of-2 L1d set conflicts, 32-byte store amplification on `w == 1` runs, epoch cuts, and the `wire_fwd_edges` readback pass.  
   **Control M1c:** Anti-aliased / narrow-store `OutQ16` to separate "eliminating the OutQ16 pass & traffic" from "fixing 4K-aliasing and 32B store amplification".  
   **Hypothesis M2:** Eliminating `out.resize(n + INLINE, 0)` via an audited `MaybeUninit<u8>` output lifetime wrapper (`M2a`, touching only `FlatSlice`'s ~138 KiB, `out_tail_tour` Phase 1's ~248 KiB tail tape, and Phase 2's sequential output) cuts fresh-buffer zero-fill and premature physical page commitment.

2. **Downstream (`M3` — Exact Segment-Offset Discovery -> Multi-Lane Parallel Direct Spelling + Compact L1d Deduped Dictionary):**
   In shipped OSF, `spell_out_u16_v2 + evacuate_to_edges + spell_evac_u32` takes `140.35 ms` (`28.7%` of Open, `1.66x` the pointer chase) in our Phase-0 census (and `18.9%` of total worker time in Persistent II §249).
   Phase-0 census establishes:
   - `100%` of blocks (`233/233`) trigger evacuation, evacuating `30.7%` of all `m` codes (`8.14M`) via `u16 -> u32` widening.
   - OSF seals `1,656.5` avg codes (`max 3,541` -> `26.5-56.7 KiB` `inline16`, spilling 32 KiB L1d) without short-word deduplication, although only `728.5` avg short words are unique (`1.54x` bloat).
   - Spelling runs in a single serial lane (`d += widths[w]` dependency chain, 2 separate array loads `widths[w]` + `slots[w]`, overlapping 16B stores on consecutive offsets).

   **Hypothesis M3a:** Accumulating exact per-segment output byte lengths `seg_bytes[0..96]` during `run_out_u16_v2` (from exact word lengths known free at `seal`) discovers exact output offsets `seg_off[0..96]` and the exact evacuation cut `cut` *before* spelling, enabling:
   - Zero per-page/per-LONG `safe_top` checks on segments `0..cut` (`~69%` of output),
   - 4-lane parallel disjoint spelling (`split_at_mut`, 100% safe Rust) breaking the serial `d` dependency chain and exposing 4x hardware MLP over `slots` and `spelling`,
   - Zero-widening raw-`u16` evacuation (2x `u16` packed per `u32` in dead `edges`, halving evacuation traffic) followed by 4-lane parallel spelling of `cut..96`.
   **Hypothesis M3b:** Deduplicating short words in dead `edges` header during `seal` (0 extra allocation) and embedding `len` in a single-load `Slot16` (`len <= 15` in byte 15, eliminating the separate `widths[w]` array lookup on every step) keeps the hot dictionary L1d-resident and halves dictionary loads per word.

---

## 2. Exactness, Safety, and Corpus Contracts

- **Canonical Wikidata corpus:** `wikidata.bz2` (`11,854,933 B`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 Open blocks, `209,700,196 B` decoded, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`), assembled from pinned `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`).
- **Additional corpora & edge cases:**
  - Full `cargo test --release --locked --lib` in the staged candidate crate (including `spirals::off_cycle_thick_strip_is_exact`, `open::checks`, `open::b5`, `open::outq::tests`, `rle::tests`).
  - Synthetic stress suite covering `orig_ptr` inside a thick strip (singleton emission during direct wiring), short cycles requiring `repeat`, clamped final words, non-injective records, wide code tables, `0..=256` alphabets, and malformed-input `ErrorKind` parity (bad block CRC, bad stream CRC, truncated stream, bad `orig_ptr`, unfinished RLE1 run).
- **Exactness gate (Rule 0 — mandatory for every arm):** 100% byte-exact SHA-256 match against `C0_stock` on every corpus, 100% error-kind parity on malformed streams, and 0 test failures. Any arm failing Rule 0 is disqualified until fixed.
- **Safety gate:**
  - `M1a`, `M1b`, `M1c`, `M3a`, `M3b`, `M3c`, `U1` are 100% `#![forbid(unsafe_code)]` (zero `unsafe`).
  - `M2a` / `U2` (if using `MaybeUninit<u8>`) must keep `unsafe` strictly confined to a tiny audited helper with explicit `# Safety` invariants and pass unit/Miri-style boundary checks.
- **Scope boundary:** No edits to root `src/`, root `Cargo.toml`, or workstation queue files. All code and evidence live under `research/composition-probes/zero-outq-band-direct-osf/`. Staging runs under `target/`.

---

## 3. Measurement Methodology & Decision Rules

### Stage 1: Deterministic Causal Attribution (Valgrind Callgrind)
- Run `valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes` on a 37-block real Wikidata slice (`w00.bz2`, `19,800,013 B`) under both `L2_256K` (`I1=32768,8,64 --D1=32768,8,64 --LL=262144,8,64`) and `L3_2M` (`--LL=2097152,16,64`).
- Report whole-decode and per-function `Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bcm`.

### Stage 2: Uninstrumented Paired Wall/CPU Benchmarks (2-vCPU Xeon VM)
- All arms compared against unmodified `C0_stock` (and overlay control `C1_base`) compiled with identical `rustc 1.99.1 --release` flags.
- **Regimes:**
  1. **Borrowed pool, 1 worker (`BzReader::parallel_in_memory_as(data, 2, Some(1))`)** on `wikidata.bz2` (recycled buffers, whole-reader consumption via LE64 fold).
  2. **Borrowed pool, 2 workers (`BzReader::parallel_in_memory_as(data, 3, Some(2))`)** on `wikidata.bz2` (full 2-vCPU saturation, concurrent L2/L3 pressure).
  3. **Fresh-`Vec` whole-output contract (`decode_owned` per block with fresh `Vec::new()` + contiguous assembly)** on `wikidata.bz2` (isolating `M2a` zero-fill and physical page commitment; recording wall ms, minor page faults via `/proc/self/stat`, and peak RSS `VmHWM`).
  4. **Open-only isolated stage timer** (separate instrumented build, never mixed with uninstrumented wall timings) to attribute exact ms deltas to `resize`, `pass1`, `induced`, `wire`, `chase`, `spell`, and `evac`.
- **Statistical discipline:**
  - Interleaved paired rounds with reversed order (`N >= 10` rounds per cell, after 1 discarded warmup).
  - Report median wall ms, geometric mean paired ratio vs `C0_stock`, descriptive 95% t-interval on log ratios, win count, peak RSS, and minor faults. No outlier trimming.

### Frozen Decision Rules (VM Exploratory Scope)
- **Instrumentation check:** `C1_base / C0_stock` must be within `[0.985, 1.015]` (or have CI straddling `1.00`).
- **Mechanism PASS (worthy of composition / i9 transfer follow-up):**
  - Rule 0 exactness + safety PASS,
  - Whole-reader paired geometric mean ratio `<= 0.97` with upper 95% CI `< 1.00` (or `>= 5%` isolated stage reduction with no whole-reader regression and causal Callgrind `Ir`/`DLmw`/`DLmr` confirmation),
  - Peak RSS ratio `<= 1.02` vs `C0_stock` (zero new persistent worker scratch).
- **Mechanism STOP (scoped negative result):**
  - Whole-reader ratio `>= 1.00` (or CI lower bound `> 0.985`) with Callgrind identifying the exact physical obstruction (e.g., cache-miss trade-off, branch mispredicts, or instruction overhead). Negative results are preserved with their exact diagnosis.
- **Physical i9 transfer:** Clearly distinguished from VM results; no i9 speed claim is made from VM runs.

### Finite Budget
- Target completion well within 90 minutes, `$0` workstation spend, at most 3 iterative refinement cycles guided by Stage 1 Callgrind & Stage 2 profiles.
