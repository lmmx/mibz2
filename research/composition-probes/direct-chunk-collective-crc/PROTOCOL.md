# Protocol: Collective Direct-Chunk Verification, Selector Co-Design, and Sparse Relocation-Delta CRC

- **Investigation:** `decoder-composition--direct-chunk-collective-crc`
- **Mechanisms:**
  1. `direct-chunk-local-group-clmul`
  2. `crc-aware-selector-boundary-codesign`
  3. `sparse-relocation-delta-and-weighted-direct-crc`
- **Status:** Frozen before any timed run.
- **Scope:** Research probe only (`research/composition-probes/direct-chunk-collective-crc/`). No production `src/` or release-gate change.

## Question

Can three fundamentally different collective verification mechanisms eliminate the CRC-32/BZIP2 fragmentation cliff observed in #3103 (191,735,268 table lookups across 3,992,660 Priority-N pieces vs 28,004 whole-block lookups), #3102 (12,068 dual-order deferred-placement pieces with 163.4M mod-8 shifted bytes), and Persistent III's weighted relocation (24,643,809 untrimmed pieces with 12,029 count vertices, 344 at piece front):

1. **Direct Chunk-Weighted Local-Group 95-Bit PCLMULQDQ (`M1a` logical streaming, `M1b` sequential physical-order with zero scatter reads and co-shifted run coalescing)**: eliminate per-piece folding, per-piece tail shifts, per-piece Barrett reductions, and byte lookup tables by weighting every 8B/16B chunk directly into a 95-bit accumulator via an 8 KiB L1d `XPOW_PAIR[0..512]` table (depth-1 ILP, 1 `pclmulqdq` per `<= 8B` piece, 2 `pclmulqdq`s per 16B chunk, 2 `pclmulqdq`s per <=512B group, 1 Barrett reduction per block).
2. **Header-Only CRC-Aware Selector & Boundary Co-Design (`M2`) + Isolated Silicon Dissection**: test whether header-only selector policies (contiguous window, switch-penalized DP, dominant-table selection, and 64B-snapped minimum-span gating) can escape #3103's fragmentation cliff at the same 50% selector budget, and split CRC-alone vs `Fold`-alone vs joint `CRC+Fold` across `Natural`, `Stable`, and `Row` address orders plus explicit gather-to-contiguous.
3. **Sparse Relocation-Delta Multi-Order Verification (`M3a`) + Direct-Chunk Weighted-Relocation Verification (`M3b`)**: verify alternative orders on #3102 with zero payload reads by XORing only relocated piece deltas `u_k * (w(S'_k) ^ w(S_k))` and phase-rotated 8-lane `Fold` sums; and verify all 24,643,809 untrimmed Persistent III weighted pieces (including all 344 count-at-front vertices) using direct-chunk 1-`pclmulqdq` tiny pieces and the closed-form RLE1 run polynomial `a(x) * G_r(x) mod P(x)`.

## Corpus & Decoder-Derived Workloads

Pinned corpus: `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 12 streams, 209,700,196 expanded bytes).

- **W1 (Priority-N, #3103):** Exact reconstruction via `research/composition-probes/deferred-placement/priority.rs` rules: 501,448 selectors, 250,613 picked, 185,062,748 internal links, 2,162,434 raw spans >= 32B (125,153,425 raw B), trimmed to 2,162,394 early pieces + 1,830,266 late gaps = **3,992,660 pieces** across `Storage::Natural`, `Storage::Stable`, and `Storage::Row`.
- **W2 (Dual-Order Deferred Placement, #3102):** Exact reconstruction via `layout.rs` + `selections.tsv`: 233 changed blocks (**12,068 pieces**, 186,263,580 relocated B, 163,436,346 mod-8 shifted B) + 198 trivial blocks, one physical row-ordered rendering verified in both Order 0 and Order 1 for exact CRC-32/BZIP2 and exact `Fold` (`folds[0].wrapping_mul(4) == 2207528678264994632`).
- **W3 (Persistent III Weighted Relocation):** Exact Rust reproduction of `weighted.hpp` (commit `4adb502cb6d6cc07d4b7cf35431b9bbb1fb19459`): all **24,643,809** untrimmed descending-root-order pieces, **12,029** accepted count vertices, **11,985** edited pieces, **344** count-at-front pieces.

## Baselines & Accounting Contract

Every timed arm charges **all** acquisition and composition work required by that arm:
- Prefix sums / suffix-offset computation (for physical-order arms)
- Local group packing / boundary bookkeeping
- Co-shifted run coalescing scan (when enabled)
- Summary acquisition + delta composition (for W2 dual-order)
- RLE1 count-vertex run polynomial evaluation (for W3)
- Memory traffic reported as algorithmic bytes read/written (payload + descriptors + metadata) and exact lookup/PCLMULQDQ operation counts.

Arms compared:
- `A0`: Unfragmented whole-block `src/crc.rs` (`clmul_update` floor, 28,004 table lookups).
- `A1`: Shipped per-piece `src/crc.rs` in logical order (191,735,268 table lookups on W1).
- `A2`: Strong individual short-piece 16B PCLMULQDQ + per-piece Barrett baseline (separates individual short-piece speedup from collective mechanisms).
- `A3`: Gather-to-contiguous buffer + whole-block `src/crc.rs` (charged with `memcpy` gather cost).
- `M1a`: Direct chunk-weighted 95-bit local-group PCLMULQDQ (logical streaming, zero prefix sum, 8 KiB L1d `XPOW_PAIR[0..512]`, 1 Barrett/block).
- `M1b`: Direct chunk-weighted physical-order PCLMULQDQ (zero logical scatter reads, unreduced 63-bit global suffix weights, 1 Barrett/block), with `M1b-coal` (co-shifted run coalescing) and `M1b-joint` (physical-order joint `CRC + Fold`).
- `M2`: Header-only selector policies (`P0` Priority-N, `P1` contiguous window, `P2` switch-penalized DP, `P3` dominant-table set, `P4` min-span/64B-snapped) plus isolated `CRC-only` vs `Fold-only` vs `CRC+Fold` dissection across `Natural`/`Stable`/`Row`.
- `M3a`: Dual-order sparse relocation-delta verification on W2 (Order 0 physical summary + Order 1 zero-payload delta).
- `M3b`: Direct-chunk + closed-form RLE1 run-polynomial (`a(x)*G_r(x) mod P`) verification on W3's 24,643,809 pieces vs `weighted.hpp` 32x32 GF(2) bit-matrix shifter and `A1`/`A2`.

## Correctness, Safety & Decision Rules

1. **Exactness:** 100% match against `src/crc.rs::update_bytewise` and `b.crc` on all 431 blocks (W1, W2 Order 0 & Order 1, W3), all 12 combined stream CRCs, exact `Fold` on W2 Order 0 & Order 1, plus unit tests over all lengths `0..=1024`, alignments `0..16`, arbitrary cuts, bit flips, piece swaps, and all 256×256 `(byte, count)` RLE1 run polynomials.
2. **Memory safety (B5):** Unsafe SIMD intrinsics confined to a single audited module with explicit bounds/red-zone invariants and runtime feature dispatch; all driver/oracle/policy code `#![forbid(unsafe_code)]`.
3. **Timing protocol:** Interleaved rounds (`N = 11` timed rounds after 1 warmup round) across all 431 blocks (full-corpus 209.7 MB streaming, exceeding L3) plus per-block hot-L2 breakdown on representative blocks; report median ms, effective GB/s, IQR, and paired ratio vs `A0`, `A1`, `A2`.
4. **Pass criteria (frozen):**
   - Exactness: 0 mismatches across all unit tests and all 431 blocks on W1/W2/W3.
   - Lookup elimination: `>= 99.9%` reduction in CRC table lookups on W1 (`191,735,268 -> <= 30,000`).
   - Performance: `M1a` or `M1b` achieves `>= 2.0x` total end-to-end speedup (all acquisition charged) over `A1` AND `>= 1.25x` over `A2` on W1 (and/or W3); `M3a` eliminates `>= 95%` of Order 1 verification time vs full re-scan on W2; `M2` quantifies whether header-only selector policies escape #3103's cliff or prove a structural obstruction.
5. **Budget:** Single bounded local devbox investigation; no workstation queue dispatch; clean PR integration or exact-head handoff within the 2-hour lease.
