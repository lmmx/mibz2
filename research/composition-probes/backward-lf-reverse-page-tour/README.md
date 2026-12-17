# Backward-LF Construction + Reverse-Indexed Deferred Tour Pages

- **Claim ID:** `decoder-composition--backward-lf-reverse-page-tour`
- **Programme:** `decoder-composition`
- **Mechanism:** `backward-lf-seq-ramp-reverse-page-tour`
- **Draws on:** `frontier/deltas/2026-12-02-open-lf-seq-wire.md` (`open-lf-seq-wire`), `docs/journal/2026-12-17-moonshots/README.md` (Rank 5), `docs/journal/2026-12-17-neon-moonshots.md` (#3), `docs/journal/2026-12-17-carbon-moonshots.md` (#2)
- **Pinned baseline (`origin/master`):** `4436c674769ec1d356b824c0f74da2a398c7b239` (v0.5.33)
- **Scope:** Standalone research prototype crate under `research/composition-probes/backward-lf-reverse-page-tour/`. Zero edits to root `src/`, root `Cargo.toml`, or workstation queue files.

## Frozen Question & Hypothesis (Frozen Before Any Timing)

On `origin/master` (v0.5.33), `OpenCells` wires its retained-row automaton in the forward (`FL`) direction (`edges[dest] = (code << bits) | j`), which requires:
1. `out.resize(n + 16, 0)` zero-fill and scattering every thin retained row's rank into 256 chunked byte queues (`OutQ16`, `construct_first_slot8`) during Pass 1 (~10% of Wikidata x4 CPU).
2. Draining `OutQ16` via scattered scalar writes into `edges[dest]` during `wire_fwd_edges` (~5% of Wikidata x4 CPU).

Earlier `open-lf-seq-wire` (`2026-12-02`) flipped `edges` to backward `LF` (`edges_lf[j] = (code << bits) | dest`), deleting `OutQ16` and `out` zero-fill and winning `15.8–20.2%` on dense Open blocks (`open_dense_rn`), but stalled at `1.003–1.072x` on sparse Open blocks due to two pre-0.5.33 bottlenecks:
1. **Backward byte-spelling math:** `WalkLf::run_4` wrote bytes right-to-left into 4 KiB slabs with extra `LONG`-word cursor math (`+8.3–10.9%` Ir).
2. **Double `records` scan & scalar MTF:** `pass1_fast` and `wire_lf_fast_narrow` scanned `records` twice, and fusing safe scalar `u128` MTF lost `6.6x` vs AVX2 `front_avx2`.

**What is new in v0.5.33:**
1. **Reverse-indexed 2-byte code pages:** v0.5.33's `out_tail_tour` (`chase_pages` + forward `spell_direct_settle` / `Program::spell`) separates pointer-chasing from byte-spelling via a compact `u16` code tape in `512`-byte (`256`-code) pages. Walking `edges_lf` backwards visits the exact same `u16` codes in exact reverse order while every dictionary word remains in normal forward byte order. Filling each 32-code quantum (`batch[lane][31 - step]`) and each page from back to front, prepending pages, and reversing `path` lets the unchanged forward speller read the exact same forward code stream with zero backward byte-spelling math and zero `inline_ra`.
2. **AVX2 8-wide sequential ramp wiring:** Because `wire_lf` writes `edges_lf[0..m]` strictly sequentially in L-order from a 3 KiB L1d cursor table (`cur_band[256]`, `cur_rv[256]`), thin runs (`w <= 16`) can be emitted as 1–2 AVX2 8-wide `_mm256_add_epi32` + `_mm256_storeu_si256` sequential ramps.
3. **Fused AVX2 MTF + Pass 1:** `runs::front_avx2` already computes `counts[a]` and emits `records: Vec<u16>`. Recording the ~3,544 thick strips (`w > 16`, `0.36%` of rows) and `thick_rows[a]` inside `front_avx2` derives `thin[a] = counts[a] - thick_rows[a]` with zero separate Pass 1 scan over `records`.

## Frozen Arms & Controls (Single Binary, Same `origin/master` Baseline)

- **`Ctrl` (exact v0.5.33 baseline):**
  - `Ctrl_open`: Shipped `out.resize(n + 16, 0)` + `construct_first_slot8` (`OutQ16` AVX2) -> `endpoint::induced` -> `wire_fwd_edges` -> `chase_pages` (8-lane forward) -> `spell_direct_settle` (forward spelling + 8 KiB local RLE1+CRC).
  - `Ctrl_worker`: Shipped `runs::front` (AVX2 MTF+RLE2) -> `Ctrl_open` (or `Segmented` fallback) -> CRC verification.
- **`A1_lf_safe` (`#![forbid(unsafe_code)]` construction + reverse-page tour):**
  - Zero `OutQ16`, zero `out` zero-fill; `pass1_fast` -> unchanged `endpoint::induced` -> `wire_lf_fast_narrow` (3 KiB L1d packed `cur_rv`, sequential stores) -> `chase_pages_rev` -> identical forward `spell_direct_settle`.
- **`A2_lf_avx2` (`A1` + AVX2 8-wide sequential ramp wiring):**
  - Replaces sequential stores in `wire_lf_fast_narrow` with AVX2 8-wide `_mm256_add_epi32` ramps (`w <= 8` in 1 store, `9..=16` in 2 stores, +16 `u32` padding on `edges_lf`).
- **`A3_fused_mtf_lf` (Fused AVX2 MTF+RLE2 -> `OpenLF` Pass 1 + `A2`):**
  - Eliminates separate `pass1_fast` by recording thick strips (`w > 16`) and `thick_rows[a]` directly inside AVX2 `runs::front`, then `endpoint::induced` -> `wire_lf_avx2` -> `chase_pages_rev` -> forward `spell_direct_settle`.
- **`A4_program_audit` (Deferred `Program` + `interval_rle::edited_length` audit):**
  - Benchmarks `chase_pages` vs `chase_pages_rev` + `Program::spell` (forward) and audits whether `interval_rle::edited_length` (which reads forward `FL` `edges[r]`) can be preserved or adapted under `edges_lf`.

## Frozen Exactness & Safety Gate (Rule 1 — Mandatory Before Any Performance Claim)

1. **Exhaustive finite columns:** Byte-exact vs `mibz2::bwt::Plain` on all $2^n$ binary ($n = 1..=8$) and $3^n$ ternary ($n = 1..=5$) columns across all marks $p \in [0, n)$ and limits `{1, 2, 3, 4, 16}`.
2. **Edge cases & stress:** Single-byte blocks, periodic/multi-cycle columns, `mark` inside thick strip, `LONG` words (`> 16 B` and `> 4096 B`), `m ∈ {255, 256, 257, 65535, 65536}`, non-injective `seq_to_unseq` fallback.
3. **Real-corpus parity:** 100% byte-for-byte and CRC-32 parity vs `mibz2::decode_block` on every block of Wikidata (`corpora/wikidata.bz2`, SHA-256 `82f65ace...`) and non-Wikidata corpora (`open_dense_rn.bz2`, `open_mid_rn.bz2`, `rust_src.bz2`, `docs_md.bz2`).
4. **Malformed-input parity:** Exact `ErrorKind` parity on `BadOrigPtr`, `BlockCrc`, `RunTooLong`, `BlockTooLong`, and truncated streams.
5. **Memory safety:** Explicit B5 preconditions and debug assertions on any `unsafe` AVX2/pointer code; zero UB.

## Frozen Kill Rule (Rule 2 — Frozen Before Any Timing)

- **Measurement protocol:** Paired interleaved wall timings (`n = 15` rounds, pinned CPU 0) on **both** `default` and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`) release builds, charging every cost including setup and fresh output memory where applicable. Measured on Wikidata (`corpora/wikidata.bz2`) and non-Wikidata corpora (`open_dense_rn.bz2`, `open_mid_rn.bz2`, `rust_src.bz2`, `docs_md.bz2`). Report median ratio, 95% bootstrap CI, win count, stage breakdown (`MTF+Pass1`, `Induce`, `Wire`, `Chase`, `Spell+RLE1+CRC`), and peak scratch bytes.
- **CLEAR (warrants queuing an i9 run behind existing work):** Rule 1 100% PASS, AND at least one arm (`A1`, `A2`, or `A3`) achieves on Wikidata (`corpora/wikidata.bz2`):
  1. `>= 25%` reduction (`ratio <= 0.75`) on the targeted `Pass1 + Wire` (or `MTF + Pass1 + Wire` for `A3`) stage time without regressing `Chase` enough to drop `Pass1 + Wire + Chase` reduction below `20%`, AND
  2. Disjointly faster paid total worker wall (`95% CI_hi < 0.96`, i.e., `>= 4%` whole-worker speedup, or `>= 5%` on `Open` construction+tour+spell) on **BOTH** `default` AND `JCC-32B` builds, AND
  3. Non-regressing on non-Wikidata corpora (`CI_lo <= 1.02` on `rust_src`/`docs_md` and preserving/improving the dense-Open win on `open_dense_rn`), AND
  4. Peak per-worker scratch `<= 1.00x` `Ctrl`.
- **KILL (stops the idea; no i9 run registered):** If after pricing `A1`, `A2` (AVX2 ramps), and `A3` (fused AVX2 MTF+Pass1):
  - Targeted `Pass1 + Wire` (or `MTF + Pass1 + Wire`) cut is `< 25%` on Wikidata, **OR**
  - Paid total worker wall on Wikidata fails `CI_hi < 0.96` on **either** `default` or `JCC-32B` build, **OR**
  - Reverse-page capture slows `Chase` enough to erase the `OutQ16` deletion gain, **OR**
  - Peak scratch exceeds `1.00x` `Ctrl` without an offsetting memory-neutral path.

## Cross-Session Construction Composability Plan

Explicitly evaluate and report whether backward-LF construction makes:
- **Session 3** (construction without placeholder pieces or word copying in `endpoint::induced`) easier or harder to combine, and
- **Session 4** (merge unsplit runs before construction) easier or harder to combine.
