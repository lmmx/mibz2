# Decoupled Multi-Lane Open Pipeline (`decoder-composition--decoupled-open-pipeline`)

Standalone `#![forbid(unsafe_code)]` capability probe investigating whether decoupling the `OpenCells` multi-lane walk into **Phase A (pure `K`-lane pointer chase into a tiny L1d code buffer)** and **Phase B (single-lane zero-spill sequential word spelling)** unlocks `K = 8..12` L2/L3 memory-level parallelism at `<= 80 KiB` arena scratch and composes multiplicatively with `Slot8`/lazy-`thin` `A6a`, unpacked-`SoA` `A6b`, raised `LIMIT`, and streaming `RLE1+CRC` (`A9`).

## Capability Summary

- **Reusable Operation (`src/open/decoupled.rs::walk`):**
  - **Inputs:** Packed `Open` `edges: &mut [u32]`, `spelling`, `inline16`, `lens`, `n`, `mark`, `bits`, reusable `DecoupledArena<2048>` (`65.6 KiB` peak at `K=8, B=128, ANCHORS=32`).
  - **Outputs:** Exact `n` BWT-inverted bytes in `out` (with clean anchor-tag stripping, periodic/multi-cycle `repeat` support, and automatic `emit` fallback for `wide`, `words > 65536`, `m < 256`, `bits >= 31`, or corrupt non-bijective edges).
  - **Measured Cost Regime (233 Open Wikidata blocks, `209.7 MB`, VM diagnostic):**
    - Executes `+17.1%` more instructions (`40.93` vs `34.95 Ir/step`) with identical L2 misses (`19.94M` vs `19.16M`), **yet runs `0.821–0.888x` (`-11.2%..-18.0%`) faster** when `edges` miss L2/L3 (`wd8_b128_v2`: `0.857–0.888x` at `65.6 KiB <= 80 KiB` arena; `wd12_b128_v2`: `0.821–0.868x`).
    - Inside a full paid Open worker (`A5+A6a+A6b+A6c+A7+A9`), `p4_slot8_soa_d8_l32` (`536.49 ms` `JCC WARM`) beats matched `p4_slot8_soa_w0_l32` (`556.26 ms`) by `-19.8 ms` (`-3.6%` whole-worker).
- **Scoped Obstructions Established:**
  - **Pure-safe streaming SWAR `RLE1+CRC` (`StreamRleCrc`):** `1.141x` slower than shipped AVX2 `unrle` + PCLMULQDQ `crc32` (`0.93 Ir/B`) while costing `+900 KiB/worker` staging buffer.
  - **Pure-safe `u128` top-16 MTF-to-Slot8 fusion (`pass1_fused_u128_mtf`):** `1.212–1.239x` slower than AVX2 `runs::front_avx2` (`2.14 Ir/B`) + `pass1_slot8_records`.
  - **Full safe-Rust Open worker `Ir/B` floor:** Stacking `Slot8` A6a (`-36.7%`) + `SoA` A6b (`-45.8%`) + `LIMIT=32` cuts total Open worker work from `15.59 -> 13.41 Ir/B` (`-13.97%`; `14.31 Ir/B` with `d8` walk), missing the frozen `>= 15% Ir` / `>= 12%` CPU Rule 2 bar and proving that reaching `<= 10.3 Ir/B` (10 GB/s) requires SIMD-fused MTF or deeper contraction to shrink `A7 Walk` steps (`m`).

## Directory Contents

- `LOG.md`: Frozen pre-data contract, decision rules, complete append-only evidence tables, memory breakdown, verdicts, and reproduction commands.
- `findings.tsv`: Structured findings (`operation`, `observation`, `obstruction`) for the conditions surface.
- `src/`: Standalone `#![forbid(unsafe_code)]` probe (`main.rs`, `open/decoupled.rs`, `open/fast_a6a.rs`, `open/fast_a6b.rs`, plus verbatim `2f59b48b` `endpoint.rs`, `lanes.rs`, `outq.rs`).
- `results/`: Raw benchmark logs, Callgrind summaries, `objdump` summary, memory reports, and `MANIFEST.sha256`.
