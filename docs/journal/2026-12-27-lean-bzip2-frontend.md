# 2026-12-27: Formalizing the bzip2 Front-End and BWT Composition in Lean 4 (`LeanBwt.FrontEnd`)

## Summary

Completed the front-end tranche (`explore--lean-bzip2-frontend`) of the mathematical specification of `mibz2` in `research/lean-bwt/`, starting from `master` (`b1ae85b5fc506e857441ca9871f6a59bf9b482ae`) while keeping every existing `WordIET`, first-return, elimination, and BWT inversion proof untouched.

Five zero-`sorry`, zero-warning Lean 4 modules (4,713 lines, 157 theorems) now live under `research/lean-bwt/LeanBwt/FrontEnd/` and are re-exported by `LeanBwt.lean`:

1. **`Errors.lean`** — exact 24-constructor `ErrorKind` mirror of `src/lib.rs`, `DecodeError`, and every format constant (`BLOCK_MAGIC`, `END_MAGIC`, `MAX_GROUPS`, `MAX_SELECTORS = 18002`, `GROUP = 50`, `MAX_CODE_LEN = 20`, `LUT_BITS = 10`, `MAX_RUN_WEIGHT = 2^21`, `CAP = 127`).
2. **`Bitstream.lean`** — pure MSB-first `readBits` algebra plus the 64-bit register-buffered `BitReg` simulator matching `src/bits.rs`, proving exact simulation (`BitReg.bits_eq_readBits`, `BitReg.peek_eq_readBits`, `BitReg.overran_iff`) and the inductive non-underflow invariant `bytePos + 8 ≤ data.length → live ≤ 63` that keeps `(63 - self.live) >> 3` safe in `refill_fast`.
3. **`MtfRle2.lean`** — 16×16 `in_use` sparse bitmap (`decodeInUseBitmap_pairwise_lt`, `decodeInUseBitmap_nodup`), bijective base-2 `RUNA`/`RUNB` RLE2 (`rle2Val_encodeRle2`, `encodeRle2_rle2Val`, `rle2Val_bound_maxRunWeight`), scalar and `[0..16)/[16..32)/[32..256)` two-level MTF (`mtfMove_perm`, `mtfMove_map`, `twoLevelMtfMove_eq_mtfMove`, `mtfDecode_mtfEncode`), CAP-127 run-stream equivalence (`decodeMtfRuns_eq_decodeMtfRle2`, `runsByteCount_eq_count_flatten`, `decodeMtfRuns_injective_maximal`), and the `Fin 256` bridge into `LeanBwt.invertBWT` (`mtfColumn_invertBWT_eq_walk`, `mtfColumn_bwt_roundtrip`).
4. **`Huffman.lean`** — packed-`u64` 6-byte selector MTF (`mtfTakeU64_eq_mtfMove`), selector run coalescing (`expandSelectorRuns_coalesce`, past-`18002` libbzip2 1.0.8 parity), 8-bit `DELTA_LUT` code-length acceleration (`deltaEntry_eq_readLengthsRef`), canonical Huffman construction and Kraft/prefix-freeness (`buildPerm_perm`, `firstCode_add_count_le_pow`, `canonical_prefix_free`, `decodeSlow_canonical_roundtrip`), unconditional equivalence of the 10-bit Root LUT + `SubLut` (`decodeRootLut1_eq_decodeSlow`) and `K=1/2/3` multi-symbol packing (`packMultiEntry_eq_decodeSlowMany`), safe-overrun 50-symbol group coalescing (`decodeTableCount_bit_bound`, `group_max_bits_eq_125_bytes`, `decodeCoalescedRun_eq_decodeGroupsRef`), and compact `u8 + pos256` `SymBuf` staging (`symBuf_pushNonEob_toSyms`).
5. **`BlockFrontEnd.lean`** — stream header `BZh[1-9]` (`parseStreamHeader_bounds`), full block header and symbol group parsing with exact `overran`-first precedence (`parseBlockHeaderRaw`, `decodeBlockItemRef`), full front-end to BWT handoff (`decodeBlockToBwtInput`), master invariant and composition theorems (`decodeBlockToBwtInput_spec`, `decodeBlockToBwtInput_invertBWT_eq_walk`, `decodeBlockToBwtInput_bwt_roundtrip`), plus 22 kernel-checked (`rfl`) executable tests covering five real `bz2.compress` bitstreams (`"hello"`, `"banana"`, `"aaaaaaabbbbbbb"`, `"abracadabra"`, empty `""`) and every front-end malformed-input `ErrorKind`.

## Shipped-Code Findings from the Front-End Audit

Auditing `src/bits.rs`, `src/huff.rs`, `src/block.rs`, `src/mtf.rs`, `src/runs.rs`, `src/stream.rs`, and `src/lib.rs` surfaced six subtle invariants that the Lean specification now captures explicitly:

- **Non-underflow in `Bits::refill_fast`:** `live` only exceeds `63` after `refill_slow` executes at `bytePos + 8 > data.len()`; monotonicity of `bytePos` prevents `refill_fast` from ever re-entering afterward.
- **`overran`-first error precedence:** Every caller of `read_item*` (`src/lib.rs:1532–1535`, `src/stream.rs:160–162, 268–275`) checks `br.overran()` before inspecting the returned `Result`, so zero-padded EOF reads map deterministically to `ErrorKind::Truncated` even when `read_block_header` provisionally returns `BadBlockMagic`, `NoSymbols`, or `End(crc)`.
- **Split `BadOrigPtr` checks:** `orig_ptr > 10 + max_len` fails in the header before Huffman table construction, whereas `orig_ptr >= n` fails post-MTF once block length `n` is known.
- **Unconditional LUT equivalence on malformed tables:** Because bzip2 builds `limit`/`base`/`perm` for arbitrary `1..=20` lengths without rejecting incomplete or oversubscribed trees up front, `decodeRootLut1_eq_decodeSlow` and `packMultiEntry_eq_decodeSlowMany` were proved without assuming `KraftValid`.
- **Automatic `Runs::injective` discharge:** Strictly ascending `in_use` output plus `s < alpha` for all decoded symbols together prove `RunsCapMaximal out.runs` unconditionally inside `decodeBlockToBwtInput_spec`.
- **Past-`18002` selector parity:** Extra selectors beyond `MAX_SELECTORS` still validate unary range (`< nGroups`) and input bounds before being discarded.

## Verification & Coverage Boundaries

- `lake build` in `research/lean-bwt`: passed (`1939` jobs, 0 errors, 0 warnings in `FrontEnd/`).
- `#print axioms`: verified all major theorems and test vectors depend exclusively on standard Lean axioms (`propext`, `Classical.choice`, `Quot.sound`, or none).
- `rg "\b(sorry|admit|axiom)\b" research/lean-bwt/LeanBwt/FrontEnd/`: clean (0 matches).
- `python3 -m unittest docs/scripts/test_build_lean_docs.py`: 5/5 tests OK.
- Full stage audit and proved-theorem vs. abstract-assumption coverage matrix live in [`research/explorations/lean-bzip2-frontend/README.md`](../../research/explorations/lean-bzip2-frontend/README.md). Rust/LLVM lowering, AVX2 intrinsic lowering, concrete 32-bit LUT bit-packing / `SUB_CAP` pool layout, `runs::ranks` queue emission, and all downstream stages (RLE1/CRC32/concatenated streams, Open/Cells/Fallback/Cooperative inversion routes, speculative magic scan/recovery, deferred placement) are documented explicitly as abstract boundaries or disjoint sibling tranches.
