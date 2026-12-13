# Prospective Frozen Contract: Collective Verification of Fragmented Decompression

Claim: `decoder-composition--collective-fragment-verification`
Date frozen: 2026-12-12 (before any timed measurements)
Draws on:
- `research/composition-probes/deferred-placement/GEOMETRY.md` (#3103)
- `research/composition-probes/deferred-placement/README.md` (#3102)
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1652-inverse-relocation.md` (Persistent III weighted relocation)
- `src/crc.rs`

## 1. Question

#3103 (`GEOMETRY.md`) proved that calling the production CRC kernel (`mibz2::crc::update_with`) once per piece on the Priority-N half-selector partition of pinned `corpora/wikidata.bz2` (3,992,660 pieces across 431 blocks, mean 52.5 B, 95.4% shorter than 128 B) forces **191,735,268** table lookups against **28,004** for whole-block CRC—and even oracle hindsight deferral keeping 50% early output forces at least **145,190,052** lookups. #3102 (`README.md`) further showed that deferred placement stores pieces in row-sorted physical order (distinct from both original and alternate logical orders), where serial per-piece CRC suffers both random scatter across 900 KiB block buffers and inability to verify early pieces before logical placement.

Can **collective verification mechanisms**—operating across entire sets of decoder-derived pieces rather than accelerating isolated per-piece calls—eliminate the table-lookup wall, eliminate logical-order scatter, decouple piece evaluation from placement order, and fuse verification with rendering or consumption, while preserving exact CRC-32/BZIP2 and `Fold` semantics and paying all acquisition, composition, and memory costs?

## 2. Exact Semantics & Corruption Contract

Every candidate must satisfy, on 100% of tested inputs without exception:
1. **Exact CRC-32/BZIP2**: polynomial `0x04C1_1DB7`, MSB-first, initial register `0xFFFF_FFFF`, final XOR `0xFFFF_FFFF`, matching `mibz2::crc::update_bytewise`, standard check vector `b"123456789" == 0xFC89_1918`, and all 431 block CRCs + 12 combined stream CRCs of pinned `corpora/wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`).
2. **Exact corruption sensitivity**: flipping any single bit in any piece (start, interior, end, 1-byte piece, final piece), swapping two unequal pieces, or shifting a seam by 1 byte produces the exact same mutated CRC as whole-block `mibz2::crc::crc32`.
3. **Exact `Fold` semantics** (for fused verification+consumption arms): exact 8-byte little-endian word sum with 0–7 byte block-end tail only (matching #3102 `fold.rs` and `folds[0].wrapping_mul(4) == 2207528678264994632`).
4. **Safety**: zero raw-pointer memory dereferences in probe SIMD code; value-based `#[target_feature]` intrinsics guarded by `is_x86_feature_detected!` with a safe scalar fallback; zero production (`src/`) modifications.

## 3. Actual Decoder-Derived Workloads

1. **Priority-N Half-Selector Partition (#3103 `priority.rs`)**:
   - All 431 blocks of `corpora/wikidata.bz2`, 209,700,196 expanded bytes.
   - Exact reproduced partition: 2,162,394 retained early pieces (125,151,265 B) + 1,830,266 late gaps (84,548,931 B) = 3,992,660 pieces.
   - Tested under all three physical storage layouts: `Natural` (logically contiguous), `Stable` (all early pieces then all late gaps), and `Row` (row-sorted physical order; physical != logical).
2. **Deferred-Placement Two-Order Witness Partition (#3102 `layout.rs`)**:
   - All 431 blocks (233 changed blocks with 12,068 pieces carrying 186,263,580 relocated bytes + 198 trivial blocks).
   - Stored in ONE row-sorted physical buffer per block, verified in BOTH `order[0]` (original) and `order[1]` (alternate).
   - Also timed end-to-end with the actual `Spelling::render` (`Cursor::direct`) renderer to price render-fused piece-digest verification against unfused render+verify.

## 4. Controls and Distinct Collective Mechanisms

### Workload A: CRC Verification (all acquisition, table, bucket, and composition work charged)
- `C0_whole`: Contiguous whole-block `mibz2::crc::crc32` (unfragmented lower bound; 28,004 table lookups).
- `C1_piece_stock`: Per-piece `mibz2::crc::update_with` in logical order (current fragmented baseline; 191,735,268 lookups on Priority-N).
- `M1_live_lane_64b`: **Continuous 4-Lane 64B-Carry Streaming** — keeps 4 PCLMULQDQ lanes live across piece seams in logical order using a 64 B L1 carry buffer and 1 Barrett reduction per block (0 table lookups, 0 copy on pieces >= 64 B).
- `M2_l1_stitch_4k`: **L1 4 KiB Stitch Buffer + Continuous 4-Lane PCLMUL** — copies fragmented pieces in logical order into a 4 KiB L1 staging buffer and folds 4 KiB chunks into live 4-lane state (0 table lookups, 1 Barrett/block).
- `M3_phys_bdr`: **Physical-Order Bucketed Deferred-Reduction Collective CRC (`PhysStream-BDR`)** — zero logical-order scatter; computes exact suffix distances `d_p` from `order` + `offsets` (charged!), streams sequentially in physical order, folds each piece to an unreduced 128-bit polynomial `V_p` (0 table lookups, 0 per-piece Barrett), shifts `V_p` by L1-resident `SHIFT_1024[d_p & 1023]` (8 KiB) into L1-resident bucket `ACC[d_p >> 10]` (~14 KiB), and performs 1 Horner fold + 1 Barrett reduction per block.
- `M4_phys_bdr_batch4`: **4-Piece Interleaved SIMD Physical-Order BDR (`Batch4-PhysStream-BDR`)** — processes 4 consecutive physical pieces concurrently across 4 independent XMM folding lanes to hide 6–7 cycle `pclmulqdq` latency on short 32–64 B pieces before bucket accumulation.
- `M5_preplace_digest_horner`: **Pre-Placement Algebraic Piece Digests + Streaming Monotonic-Window Horner Composition** — Phase 1 (order-independent, physical order) computes zero-table SIMD `C_0(w_p): u32` (4 B/piece); Phase 2 (placement-time, zero output buffer reads) combines digests in reverse logical order via 4-way unrolled 2-piece-packed `pclmulqdq` over a 4 KiB monotonic window (`LO[4096]` = 16 KiB, zero bucket array, 1 Barrett/block). Reports both total paid (P1+P2) and placement-only (P2).
- `M6_early_late_hybrid`: **Early-Digest + Late-Direct Hybrid** (Priority-N early/late split) — early phase computes 32-bit digests for the 2.16M early pieces (125.15 MB -> 8.65 MB digests); late phase combines early digests + directly evaluates the 1.83M late gaps (84.55 MB) without re-reading the 125.15 MB of early output.

### Workload B: Joint Verification + Consumption (CRC-32 + #3102 `Fold`)
- `F0_whole_unfused`: Whole-block `crc32` + whole-block `Fold` (contiguous 2-pass reference).
- `F1_piece_unfused_stock`: Per-piece `crc::update_with` + per-piece `Fold::feed` (current #3102 baseline).
- `F2_fused_live_lane`: **Single-Pass Continuous 4-Lane CRC + AVX2 `vpaddq` Fold** (shared 64 B L1 carry eliminates both CRC table lookups and Fold seam crossings; 1 memory pass in logical order).
- `F3_fused_l1_stitch_4k`: **Single-Pass 4 KiB L1 Stitch Fused CRC + AVX2 `vpaddq` Fold**.
- `F4_fused_phys_bdr_fold`: **Zero-Scatter Physical-Order Fused Collective CRC + Phase-Shifted `Fold`** — uses $\mathbb{Z}/2^{64}\mathbb{Z}$ commutativity of byte-lane contributions at phase `phi_p = pos_p & 7` to compute BOTH exact CRC-32 and exact `Fold` in ONE sequential physical pass with zero scatter.

### Workload C: Render-Fused Verification on Real `Spelling::render` (#3102 & Priority-N)
- Compares Unfused `Spelling::render` + `C1_piece_stock`, Unfused `Spelling::render` + `M3_phys_bdr` / `M1_live_lane_64b`, and **Render-Fused `Spelling::render` + L1-hot piece digest + `StreamHorner`** (charging full render + digest + composition + memory).

## 5. Measurement Protocol, Decision Rules & Finite Budget

- **Machine & Standing**: Cloud VM (`Intel Xeon @ 2.30 GHz`, AVX2 + PCLMULQDQ, 2 vCPUs, 45 MiB L3). VM timings are development screens and algorithmic/traffic discriminators, **not** i9-10900K workstation qualification or production adoption evidence.
- **Timing**: 9 interleaved paired rounds across all arms (rotating start arm each round) over all 431 blocks (209.7 MB > 45 MiB L3, so streaming full-corpus passes naturally exercise LLC-cold / DRAM-resident output buffers; also report a L1/L2-warm per-block pass where each block is verified immediately while resident). Record both monotonic wall ms and `/proc/thread-self/schedstat` thread CPU ms, reporting median and min–max / IQR.
- **Decision rules**:
  - **SUCCESS (mechanism passes)**: 100% exact across all unit tests, corruption tests, 431 blocks, 12 combined CRCs, and both #3102 orders; drives algorithmic table lookups to 0 (vs 191.7M); and demonstrates a clear, reproducible paid speedup over `C1_piece_stock` / `F1_piece_unfused_stock` in its target regime with full acquisition and memory accounting.
  - **SCOPED OBSTRUCTION**: Any arm whose paid overhead (acquisition, composition, metadata traffic, or scatter) exceeds its savings is recorded honestly with exact breakdown (no hiding Phase 1 or `d_p` acquisition costs).
- **Budget**: 90 minutes wall, 15 CPU minutes local compute, zero workstation queue usage, zero root `src/` edits.
