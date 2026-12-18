# Protocol: Shared-Action Laws in Open's Existing Four-Lane Evaluator

**Investigation:** `decoder-composition--open-four-lane-shared-actions`
**Mechanism:** `open-four-lane-law2-term-share-law6-long-outbuf`
**Date frozen:** 2026-12-12 (before any timed comparison)

## Question

Which shared-action laws from the shared path/interval calculus (`research/synthesis/shared-path-interval-calculus`) and absorbing-sentinel composition genuinely eliminate work inside Open's **existing bounded-slab evaluator** (`src/open/endpoint.rs` + `src/open/lanes.rs`, `#![forbid(unsafe_code)]`, zero 2.2 MB code tape) and yield a net fully paid wall-clock and/or memory improvement in real public `OpenCells` and `BzReader`, distinct from `onsite`'s all-product on-demand memoization and distinct from replacing `lanes.rs` with a multi-MB code-tape two-pass tour?

## Arms (private-overlay builds; `src/` untouched)

All arms compile the exact `mibz2` library with `--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Cembed-bitcode=yes -Clto=fat` (generic x86-64, runtime SIMD feature detection).

1. **`C` (Control):** Unchanged `OpenCells` (`endpoint.rs` eager `<16 B` `u128` packing + `append` + `Dictionary` `pairs`/`contents` + `lanes::walk` with `K=4, ANCHORS=16, SLAB=4 KiB, TAG=1<<31`).
2. **`L2` (Law 2 — Descriptor-Attached Terminal Byte + Long-Word Copy/Hash Elision):** Store a `LONG` (`>=16 B`) band's terminal byte `c` in the free `inline16[code][8]` slot (`(spelling[start..end], Lit(c))`); reuse already-memoized long rules in $O(1)$ without re-copying; remove `spelling.push(c)` and `Dictionary::contents` hashing/comparison for `LONG` words (keeping `pairs` for exact `(id, c)` reuse and keeping full `Dictionary` for `<16 B` short words); emit `word` + `inline[code][8]` in `lanes.rs`, `emit`, and `emit_bidirectional`.
3. **`L6` (Law 6 — Selective `LONG >= 16 B` Chunk-Safe Output-Buffer `first_pos` Memoization):** Keep Open's `u128` `<16 B` eager inline packing and short `Dictionary` 100% intact (avoiding `onsite`'s short-word L3 back-copy poison). Eliminate `self.spelling` and `append()` completely during `endpoint.rs`; retain only the `LONG >= 16 B` binary rule table compactly (`[left, right, len]` + `first_pos: u32`); during `lanes::walk`, evaluate `LONG` rules lazily on first demand into `lane.slab` and publish `first_pos[r] = chunk_base + slab_off` **post-flush** inside `flush_full_chunk` so subsequent hits across all lanes copy directly from immutable already-flushed `out` (zero `spelling` buffer, zero cross-lane races, 100% safe Rust).
4. **`L0_4` (Monoid Identity $\varepsilon$ — 4-Lane Absorbing-Sentinel Slab Walk):** Replace per-step `TAG = 1<<31` testing inside `lanes.rs` with an absorbing self-loop sentinel edge carrying the monoid identity action $\varepsilon = \mathsf{Lit}(\text{""})$ (`lens[STOP] = 0`) and guard-padded `[u8; SLAB + INLINE]` slabs (`K=4, ANCHORS=16, SLAB=4 KiB, Q=16`), zero code tape, zero extra RSS.
5. **`L0_8_2K` and `L0_8_4K` (Monoid Identity $\varepsilon$ — 8-Lane Absorbing-Sentinel Slab Walk):** Same zero-tape absorbing-identity slab walk scaled to `K=8` lanes (`ANCHORS=32, Q=16`) with `SLAB=2 KiB` (80 KiB total scratch, identical to stock) and `SLAB=4 KiB` (160 KiB total scratch, 14x smaller than `sentinel-tour-paid`'s 2.2 MB tape).
6. **`Combo` (Conditional):** Only if both an `endpoint.rs` arm and a `lanes.rs` arm improve wall time in Stage 1, compose the winners and measure interaction.

## Correctness Contract (Mandatory Before Timing)

Every arm must pass:
- 100% byte-for-byte parity against `bzip2 -dc` on pinned `wikidata.bz2` (`SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 bytes, `wikidata.raw` SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
- Exact `x4` validation (`838,800,784` bytes, `1,724` blocks, ordered little-endian `u64` fold `2207528678264994632`) across all routes (`seq`, `w2`, `w3`, `d8`).
- Full `open::` Rust unit tests (`cargo test --lib open::` run on the patched overlay tree, covering B5 arbitrary columns, periodic multi-cycle blocks, `LONG` multi-slab boundaries, corrupt edges, fallback paths).
- Synthetic malformed-stream error parity (truncated, corrupted CRC, bad `orig_ptr`, all-zero / periodic streams).

## Budget & Decision Rules

- **Stage 1 (Paired `Seq` screen on `x4`, 7 balanced shuffled rounds, fresh process per observation, 1 warmup + 1 timed pass):**
  - Record wall ms, Linux `/proc/self/stat` CPU ticks, `VmHWM` peak RSS (KiB), and arm-specific engagement/memory counters.
  - Advance an arm to Stage 2 only if median paired `arm / C` wall `<= 0.985` (or `<= 1.005` with material memory reduction worth confirming) and correctness is 100% clean.
- **Stage 2 (Multi-route `x4` confirmation on winners + `C`, 9 balanced shuffled rounds across `seq`, `w2`, `w3`, `d8`):**
  - Report all paired ratios, medians, and exact order-statistic intervals (indices 2..8 of 9).
  - Recommend physical i9 follow-up / production PR only if a safe arm achieves median paired wall `<= 0.980` on `seq` (and non-regressing CPU/wall on `w2`/`w3`/`d8`) with `<= 1.03` peak RSS; otherwise record a clean scoped STOP with exact elimination-vs-moving attribution and no i9 launch.
