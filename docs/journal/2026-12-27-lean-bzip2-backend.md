# Lean 4 Back-End Formalization: RLE1, CRC-32/BZIP2, Single-Block Composition, and Concatenated Stream Framing

- **Date:** 2026-12-27
- **Claim:** `explore--lean-bzip2-backend`
- **Mechanisms:** `lean-rle1-roundtrip-state-machine`, `lean-crc32-lut-slice-affine`, `lean-concatenated-stream-framing`
- **Branch:** `research/lean-bzip2-backend` (from `master` `b1ae85b5fc506e857441ca9871f6a59bf9b482ae`)
- **Scope:** Research-only Lean 4 formalization and stage audit; zero `src/` edits, zero modifications to existing `LeanBwt` proofs, no cost modelling, no Rust MIR verification, no performance experiments, no heavy CI, no workstation dispatch.

---

## 1. Motivation & Disjoint Partition

Within the bzip2 decoder formalization wave starting from `research/lean-bwt` (which already proves `WordIET`, `FirstReturn`, `Elimination`, and `Inversion`), this investigation owns the post-BWT back-end and stream-framing layer in `research/lean-bwt/LeanBwt/BackEnd/` and `research/explorations/lean-bzip2-backend/`:

1. **RLE1 expansion, planning, in-place shifting, streaming, quartet detection, and encoder roundtrip** (`src/rle.rs`, `src/crc.rs:has_rle1_quartet`, `clmul_update_clean_rle1_avx2`).
2. **CRC-32/BZIP2 algebraic specification and implementation equivalence** across bit-level stepping, 256-entry LUT, 16-table slice-by-16/8/1, arbitrary chunk tiling, 4×128-bit 512-bit-folding CLMUL/PMULL over `(ZMod 2)[X]`, and combined stream CRC rotation/XOR (`src/crc.rs`, `src/stream.rs`, `src/lib.rs:combine`).
3. **Single-block BWT + RLE1 + CRC composition** linking the existing `LeanBwt.BWT` and `LeanBwt.Inversion` theorems (`invertBWT_bwt`, `tourReadout_bwt`, `elimToPrefix_spec`) directly to every shipped finishing route (`finish`, `decode_block`, `decode_owned`, clean-RLE1 fast path) and header/post-MTF error guards (`Randomised`, `BadOrigPtr`, `RunUnfinished`, `BlockCrc`).
4. **Concatenated stream framing, range partitioning, and malformed-input semantics** (`src/stream.rs`, `src/block.rs` header dispatch, `src/lib.rs:decode_blocks`, `combine`, `src/read.rs`), leaving a clean `BodyParseOutcome` attachment interface for `LeanBwt/FrontEnd/` and clean range-combining composition for `LeanBwt/Parallel/`.

---

## 2. Shipped Behaviour Audit Highlights

Auditing `src/rle.rs`, `src/crc.rs`, `src/stream.rs`, `src/block.rs`, `src/lib.rs`, and `src/read.rs` at `b1ae85b5` surfaced several non-obvious invariants that were encoded directly into the Lean 4 specification and verified by theorem and kernel test witnesses:

- **RLE1 count semantics (`src/rle.rs:9-64, 349-416`):**
  - Four equal bytes at EOF with no count byte return `ErrorKind::RunUnfinished` (`unrle [a,a,a,a] = .error .runUnfinished`).
  - `[a,a,a,a,0]` shrinks 5 input bytes to 4 output bytes; `[a,a,a,a,a]` treats the 5th `'a'` (`97`) as `extra`, emitting `4 + 97 = 101` copies; `[x,x,x,x,255]` emits `259` copies.
  - `unrle_in_place` uses `shift = max(0, max_k ∑_{j<k} (extra_j - 1))` (a `max` over *prefix* net growths, not just final net growth) so `dst ≤ src` holds before every copy/fill step (`inPlace_dst_le_src`, `inPlaceLoop_invariant`, `unrleInPlace_eq_unrle`), falling back to out-of-place `unrle` when `shift > n` or `n > u32::MAX`.
- **Clean-RLE1 quartet filter (`src/crc.rs:239-354`):**
  - Absence of any 4-equal-byte quartet makes RLE1 the exact identity (`unrle_of_not_hasRle1Quartet`), justifying direct CRC over inverted bytes (`finishBlockCleanFastPath_eq`).
  - The AVX2 64-byte adjacency bitmask `m & (m >> 1) & (m >> 2)` and cross-block seam `cross = (m << 2) | (prev_m >> 62)` masked with `& 3` exactly detect every quartet inside and across 64-byte boundaries (`adjMask_tri_getLsbD`, `cross_seam_bits`, `hasRle1Quartet_append`).
- **CRC-32/BZIP2 equivalence (`src/crc.rs:8-235`):**
  - Non-reflected MSB-first CRC-32 with `POLY = 0x04C1_1DB7`, init `0xFFFF_FFFF`, final XOR `0xFFFF_FFFF` (`"123456789" -> 0xFC891918`).
  - Proved algebraically via GF(2) linearity of `crcBitStepN` (zero brute-force 256-case table enumeration) that `table0`, the 16-table recurrence `tableJ`, slice-by-8, and slice-by-16 (`crcUpdateSliced`) equal bit-level stepping (`crcUpdateBitwise`) on every `(s, bs)`.
  - Via a polynomial homomorphism `bvToPoly : BitVec n → (ZMod 2)[X]` modulo `crcModPoly = X^32 + bvToPoly crcPolyBV`, proved `xpowMod n` equals `X^n %ₘ crcModPoly`, `crcUpdateBitwise s bs` equals `(poly(s) * X^(8*len) + poly(bs) * X^32) %ₘ crcModPoly`, `clmul64` computes exact GF(2) polynomial multiplication, and 4×128-bit lane folding with `(K_HI, K_LO) = (xpowMod 576, xpowMod 512)` reproduces `crcUpdateBitwise` identically for all `data.length ≥ 128` (`clmulUpdate_eq_bitwise`, covering both x86-64 `clmul_update` and ARMv8 `pmull_update`).
- **Stream framing & error precedence (`src/stream.rs:62-353`, `src/lib.rs:1340-1562`):**
  - `Empty` (0 bytes), `NotBz2` (bad first 4 bytes or `< 4` bytes), `TrailingData` (non-empty non-`BZh[1-9]` bytes after a completed stream — an intentional divergence from `libbzip2`).
  - `br.overran()` at EOF always produces `Truncated`, taking precedence over item parse errors (`decodeStreamsAux_overran_truncated`).
  - Between concatenated streams, EOS aligns to `bit.div_ceil(8) * 8` (`alignToByte`), ignoring padding bits strictly before the byte boundary.
  - `Scanner` accumulates `combined = combined.rotate_left(1) ^ symbols.crc` using each block's *stored* CRC while workers verify `computed_crc == stored_crc`; `stored_eq_computed_combined_crc` proves these coincide whenever all blocks pass `finishBlock`.
  - `decode_blocks` + `combine` range splitting preserves output bytes, block count, and combined CRC (`rotlN_mod32`, `combineCrcs_append`, `decodeBlockRange_append`), with explicit `RangeOvershoot` rejection (`decodeBlockRange_overshoot`).

---

## 3. Artifacts & Module Inventory

- `research/lean-bwt/LeanBwt/BackEnd/Error.lean` — 24 `ErrorKind` variants, `DecodeError`, framing constants, `parseHeaderLevel`.
- `research/lean-bwt/LeanBwt/BackEnd/Rle1.lean` — reference `unrle`, scalar index equivalence, `findRuns`/`plan`, `unrle_in_place` shifted buffer verification, streaming `Expand`, quartet filter & AVX2 seam masks, `rle1Encode` roundtrip.
- `research/lean-bwt/LeanBwt/BackEnd/Crc32.lean` — bitwise CRC-32/BZIP2, GF(2) linearity, `table0`/`tableJ`, slice-by-8/16 equivalence, chunk tiling homomorphism, `(ZMod 2)[X]` polynomial model, `xpowMod`, `clmul64`, 4-lane 512-bit CLMUL/PMULL equivalence, combined stream CRC range-merging.
- `research/lean-bwt/LeanBwt/BackEnd/BlockCompose.lean` — `LinearOrder UInt8`, equivalence of all 5 block-finishing paths (`finishBlock`, sliced, CLMUL, in-place tiled, clean-RLE1 fast path), header/post-MTF error guards, and end-to-end single-block roundtrip theorems composing `rle1Encode` + `bwtLast`/`bwtOrigPtr` + `invertBWT` / `tourReadout` / `elimToPrefix`.
- `research/lean-bwt/LeanBwt/BackEnd/Stream.lean` — `alignToByte`, MSB-first `readBitAt`/`readBitsAt`, `parseStreamHeaderAt`, `parseBitstreamItem` (with pluggable `BodyParseOutcome`), `decodeStreams` state machine, malformed-input theorems, concrete empty-stream theorem, stored-vs-computed combined-CRC theorem, and `decodeBlockRange` partition/overshoot theorems.
- `research/lean-bwt/LeanBwt/BackEnd/Tests.lean` — kernel-checked (`rfl`/`decide`, zero `native_decide`) witnesses for CRC-32/BZIP2 `"123456789" = 0xFC891918`, RLE1 edge cases, and 11 concrete stream framing / malformed-input byte vectors.
- `research/lean-bwt/LeanBwt/BackEnd.lean` + root export in `research/lean-bwt/LeanBwt.lean`.
- `research/explorations/lean-bzip2-backend/README.md` — full stage/entry-point audit table and end-to-end theorem-vs-assumption coverage matrix.

---

## 4. Verification Summary

- `lake build` in `research/lean-bwt` (Lean `v4.37.1`, Lake `5.0.0`): **passed (`Build completed successfully (2969 jobs)`)** with **zero errors and zero warnings** in all `LeanBwt.BackEnd.*` modules.
- Lexical scan for `sorry`, `axiom`, `native_decide`, `bv_decide` across `research/lean-bwt/LeanBwt/BackEnd*`: zero occurrences in code/proofs.
- `#print axioms` audit across all 60+ main theorems and test witnesses: strictly within standard Lean axioms (`propext`, `Classical.choice`, `Quot.sound`); zero `sorryAx`, zero `Lean.ofReduceBool`, zero `Lean.trustCompiler`.
- `git diff origin/master -- src/`: empty. Existing `LeanBwt/*.lean` proofs: untouched (only added `public import LeanBwt.BackEnd` to `LeanBwt.lean`).

---

## 5. Remaining Attachment Points (Explicit in Coverage Matrix)

1. Instantiating `Stream.BodyParseOutcome` with `LeanBwt/FrontEnd/`'s concrete bitstream/Huffman/selector/MTF/RLE2 decoder closes the single-stream end-to-end theorem from raw compressed `.bz2` bytes to verified output bytes.
2. Attaching `explore--lean-bzip2-parallel-placement` to `Stream.decodeBlockRange_append` closes speculative block-magic scan, deferred exact-length placement, and multi-threaded ordered output.
3. Optional follow-on: formalizing the feature-gated `atlas-settle-v6` Barrett 4-lane tree reduction (`src/crc.rs:369-455`) and streaming `Source` lookahead-growth equivalence (`MAX_ITEM` / `BlockTooLarge`).
