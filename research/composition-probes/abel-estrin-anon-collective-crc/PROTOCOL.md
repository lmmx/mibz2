# Frozen Experimental Protocol: `abel-estrin-anon-collective-crc`

- **Investigation ID:** `decoder-composition--abel-estrin-anon-collective-crc`
- **Base commit:** `ffe2a7811a35b05b5576432f8c1deee1f7345950` (origin/master)
- **Corpus:** `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 12 streams, 209,700,196 expanded bytes)
- **Draws on:**
  - `research/composition-probes/deferred-placement/GEOMETRY.md` (#3103)
  - `research/composition-probes/deferred-placement/README.md` (#3102)
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1652-inverse-relocation.md` (Persistent III weighted relocation)
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1658-physical-checks.md` (#3103 Q.I–III)
  - `src/crc.rs` (production CRC-32/BZIP2 baseline)

## 1. Bounded Question

Can four algebraically distinct, exact CRC-32/BZIP2 collective verification mechanisms eliminate the fragmented verification cliff (191,735,268 table lookups across 3,992,660 Priority-N pieces vs 28,004 for whole blocks) and deferred-placement verification cost on actual decoder-derived Wikidata pieces while charging all setup, table, metadata, and memory traffic:

1. **`abel-seam-superposition-crc`**:
   - **M1a (`abel-run-coalesce` & `abel-prefix-tap`)**: Exact $\mathbb{F}_2[x]/(P(x))$ Abel summation-by-parts on contiguous physical slabs ($\bigoplus_j M_j x^{8 d_j} = F(o_K) x^{8 d_{K-1}} \oplus \bigoplus_k F(o_k)(x^{8 d_{k-1}} \oplus x^{8 s_k})$), annihilating every seam where physical adjacency matches logical adjacency ($W_k = 0$), and evaluating dual orders in one sequential physical-slab sweep.
   - **M1b (`f2-xor-superposition`)**: Exact $\mathbb{F}_2$-linearity split $\text{CRC}_0(B) = \text{CRC}_0(E_{\text{zero-masked}}) \oplus \bigoplus_{g \in \text{late}} \text{CRC}_0(L_g) x^{8 d_g}$, replacing all 2,162,394 early-piece calls with one whole-block 4-lane PCLMULQDQ pass (28,004 lookups) plus a late-gap-only XOR delta (explicitly charging zero-masking / hole-clearing and full memory traffic).
2. **`estrin-tree-monoid-compose`**:
   - Placement-independent, bottom-up $G$-ary ($G \in \{4, 16\}$) SIMD Estrin-tree composition over Persistent III's exact 4-tuple weighted-vertex monoid `(raw_len, delta, max_excess, crc0)` — requiring **zero global block length or suffix-distance pre-pass**, enabling local worker sub-tree reduction before late gaps exist and multi-thread (1T vs 2T) parallel composition.
   - Evaluated in both `PCLMULQDQ` (`x86_64`) and `#![forbid(unsafe_code)]` portable safe-Rust variants, on both `#3103` trimmed Priority-N (3,992,660 pieces) and Persistent III's untrimmed weighted-vertex pieces (preserving all 244 count-crossing pieces and all count-first pieces via $O(1)$ homogeneous-run CRC $b \cdot R_1[c]$).
3. **`anonymous-basis-deferred-crc`**:
   - Exact $\mathbb{F}_2$-linear anonymous-symbol CRC basis answering `#3103` Q.I and `#3102` (missing MTF names): computes the exact deferred CRC linear map $A_k = \bigoplus_{t: a_t = k} x^{8(\ell - 1 - t) + 32} \bmod P(x)$ over unresolved local symbol IDs *before* the entry MTF permutation $\pi$ arrives, supports associative composition of anonymous bases via $(\ell, \sigma, \{A_k\})$, and resolves the exact 32-bit CRC in $O(|U|)$ operations with zero payload re-reads once $\pi$ arrives.
4. **`diff-reloc-delta-verify`**:
   - Exact differential relocation-delta verification on `#3102`'s dual-order deferred-placement streams: $\text{CRC}_0(B_{\text{alt}}) = \text{CRC}_0(B_{\text{orig}}) \oplus \bigoplus_{i: d_i \ne d'_i} r_i (x^{8 d_i} \oplus x^{8 d'_i}) \bmod P(x)$, reading zero payload bytes for the alternate order, touching only moved pieces, and preserving exact mismatch detection on tampered permutations.

## 2. Workloads (All Actual Decoder-Derived on 431 Wikidata Blocks)

- **W1 (`#3103` Priority-N Trimmed):** Exact `priority.rs` reconstruction — 431 blocks, 209,700,196 expanded bytes, 2,162,394 early pieces (125,151,265 B) + 1,830,266 late gaps (84,548,931 B) = 3,992,660 pieces. Tested across `Natural`, `Stable`, and `Row` physical layouts.
- **W1b (Persistent III Untrimmed Weighted-Vertex):** Exact accepted RLE1 count set $D = \Psi^4 \cup I(aaaa)$ (with primary exclusion and disjoint 4-step chains) applied directly to Priority-N spans without trimming, preserving every count-crossing and count-first piece.
- **W2 (`#3102` Paired Dual-Order Deferred Placement):** Exact `layout.rs` reconstruction — 431 blocks (233 changed, 12,068 pieces; 198 trivial = 12,266 total; 11,319 moved pieces), single row-sorted physical rendering verified in both original and alternate orders (CRC + exact 8-byte `Fold`).
- **W3 (MTF-Anonymous Early Pieces):** Real decoder-derived MTF anonymous spans on all 431 blocks (both Priority-N early output spans and raw L-column selector spans before MTF stack resolution).

## 3. Controls & Baselines

- **C0 (`whole-block-crc`):** Contiguous whole-block `mibz2::crc::update_with` (28,004 table lookups; theoretical lower bound when output is already contiguous).
- **C1 (`piecewise-shipped-crc`):** Per-piece `mibz2::crc::update_with` in logical order (191,735,268 lookups on W1; `#3103` reference catastrophe).
- **C2 (`gather-copy-then-whole-crc`):** Explicitly scatter-gather copying all pieces into a contiguous block buffer (`memcpy`) followed by `C0` whole-block CRC (full copy + verify traffic charged).
- **C3 (`serial-horner-clmul`):** Standard sequential `acc = shift(acc, len_i) ^ r_i` over precomputed piece digests (control for Estrin-tree dependency breaking).

## 4. Exactness & Safety Contract (Mandatory Pass Gate)

Every arm MUST pass 100% of the following before any timing is accepted:
1. Byte-exact and CRC-exact match against `mibz2::crc::crc32` and the bzip2 header `b.crc` on all 431 Wikidata blocks (209,700,196 bytes) and all 12 stream combined CRCs.
2. W1b untrimmed weighted-vertex expansion byte-exact against W1 expanded output on all 431 blocks, and `WeightedMonoid` associative identity checked on all 431 blocks + 10,000 randomized splits (including empty pieces, 1-byte pieces, count=0, count=255, count-first pieces).
3. W2 dual-order verification exact on both Original and Alternate CRCs AND exact 8-byte `Fold` on all 431 blocks.
4. Malformed-input / corruption sensitivity: flipping any 1 bit in any piece byte, swapping any non-colliding pieces, or altering any count byte MUST produce the exact same differing CRC as `src/crc.rs` (zero false accepts).
5. B5 memory-safety hygiene: any `unsafe` block confined strictly to `x86_64` `pclmulqdq`/`sse4.1`/`ssse3` intrinsics with explicit safety invariants and tested against `#![forbid(unsafe_code)]` reference implementations across all lengths `0..=512` and all 431 blocks.

## 5. Paid-Cost Accounting & Timing Protocol

- **Environment:** 2-vCPU x86-64 Intel Xeon @ 2.30 GHz (AVX2, PCLMULQDQ, SSE4.1, SSSE3; 32 KiB L1d, 256 KiB L2, 45 MiB L3). Local VM numbers are comparative mechanism screens, NOT i9-10900K production claims.
- **Measurements:**
  - Exact algorithmic counts: table lookups, `pclmulqdq` invocations, Barrett reductions, non-annihilated seams, anonymous basis cardinalities $|U|$, metadata bytes, and memory read/write traffic (bytes).
  - Wall-clock timings: paired interleaved rounds (`R = 7` measured rounds after 1 warm-up round; reporting median, min, max, IQR, and speedup ratio vs C1 and C0) for BOTH **warm** (per-block / cache-warm) and **L3-cold / full-corpus** (streaming across all 431 blocks = 209.7 MB > 45 MiB L3) regimes.
  - Full paid cost: charge every table initialization, metadata allocation/read/write, zeroing/copying traffic, piece digestion, and composition pass separately AND as end-to-end totals (distinguishing standalone post-render verification vs render-fused zero-re-read verification).
- **Decision Rules (Frozen):**
  - **PASS (Mechanism Validated):** 100% exactness + >5× reduction in table lookups / total verification time vs `C1` (`piecewise-shipped-crc`) on W1, OR beats `C2` (`gather-copy-then-whole-crc`) under honest paid traffic on W1/W2, OR establishes an exact constructive capability (e.g. anonymous-name deferred CRC / untrimmed weighted-vertex monoid) with quantified crossover regime.
  - **SCOPED OBSTRUCTION:** If a mechanism's paid metadata/zeroing/transpose cost exceeds `C2` or `C0`, record the exact paid crossover and obstruction honestly without retuning to pass.
- **Finite Budget:** One bounded investigation within the 2-hour hold window; no workstation queue dispatch or production `src/` edits.
