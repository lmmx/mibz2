# Formal bzip2 Front-End Specification and Correctness Proofs (`LeanBwt.FrontEnd`)

**Investigation:** `explore--lean-bzip2-frontend`
**Base commit:** `b1ae85b5fc506e857441ca9871f6a59bf9b482ae` (`master`)
**Lean modules:** `research/lean-bwt/LeanBwt/FrontEnd/{Errors,Bitstream,MtfRle2,Huffman,BlockFrontEnd}.lean`
**Scope:** Executable Lean 4 reference and machine-checked equivalence/invariant proofs covering the complete `mibz2` front-end (stream header `BZh[1-9]` through bit-exact block header parsing, canonical Huffman + multi-symbol LUT + `SubLut`, MTF + bijective base-2 RLE2, CAP-127 run-stream front, and composition into `LeanBwt.invertBWT`), with zero `src/` changes, zero `sorry`, and standard Lean axioms only.

---

## 1. Disjoint Tranche Boundary

This tranche owns the front-end half of the mathematical description of `mibz2` up to the `(columnL, runs, origPtr, blockCrc, nextBitPos)` handoff into inverse BWT:

| Pipeline stage | Owned here (`LeanBwt.FrontEnd`) | Disjoint downstream tranches |
|---|---|---|
| Stream framing (`BZh[1-9]`, concatenated streams, `END_MAGIC`, combined CRC) | `parseStreamHeader`, `parseBlockHeaderRaw` EOS detection, `overran`-first precedence | Multi-stream loop, combined-CRC fold, `TrailingData` continuation |
| MSB-first bitstream (`src/bits.rs`) | Complete (`Bitstream.lean`) | — |
| Block header, selectors, delta code lengths, canonical Huffman, Root LUT (`K=1/2/3`), `SubLut`, coalesced 50-symbol groups, `SymBuf` (`src/block.rs`, `src/huff.rs`) | Complete (`Huffman.lean`, `BlockFrontEnd.lean`) | — |
| `in_use` bitmap, MTF, bijective base-2 RLE2, CAP-127 `Runs` front (`src/mtf.rs`, `src/runs.rs`) | Complete (`MtfRle2.lean`, `BlockFrontEnd.lean`) | — |
| Inverse BWT (`LeanBwt.BWT`, `IET`, `Inversion`, Open / Cells / Fallback / Cooperative) | Composition bridge into existing `LeanBwt.invertBWT` | Engine-specific equivalence proofs (Open/Cells/Fallback/Cooperative/Lanes) |
| Post-BWT RLE1 + CRC32 + stream CRC (`src/rle.rs`, `src/crc.rs`) | `ErrorKind` taxonomy only (`Errors.lean`) | RLE1 / CRC32 / interval-RLE settlement tranches |
| Speculative magic scan, recovery, deferred exact-length placement, ordered parallel output (`src/scan.rs`, `src/parallel.rs`) | Out of scope (front-end provides exact item boundary `nextBitPos`) | Parallel scanner & deferred placement tranches |

---

## 2. Shipped-Code Stage & Entry-Point Audit (`b1ae85b5`)

Every shipped front-end entry point was audited line-by-line against `src/`:

| Shipped Rust entry point | Role in `mibz2` | Lean 4 counterpart |
|---|---|---|
| `src/lib.rs:334–420` (`ErrorKind`, `Error`) | 24-variant error taxonomy + block/bit context | `Errors.lean`: `ErrorKind`, `DecodeError` |
| `src/bits.rs:14–166` (`Bits`, `Reg`, `refill`, `refill_slow`, `peek`, `skip`, `bits`, `overran`) | 64-bit MSB-first bit buffer with 8-byte fast refill & zero-padded EOF tail | `Bitstream.lean`: `readBits`, `BitCursor`, `BitReg`, `refill`, `peek`, `skip`, `bits`, `overran` |
| `src/stream.rs:116–139, 160–162, 268–275` | `BZh[1-9]` header validation (`Empty`, `NotBz2`, `TrailingData`) and `overran`-first precedence | `BlockFrontEnd.lean`: `parseStreamHeader`, `decodeBlockItemRef` |
| `src/block.rs:558–649` (`read_block_header`) | 48-bit magic, 32-bit CRC, `randomised`, 24-bit `orig_ptr` (`> 10 + max_len`), `in_use`, `n_groups`, `n_sel`, selectors, code lengths | `BlockFrontEnd.lean`: `parseBlockHeaderRaw`, `readAllTables`; `MtfRle2.lean`: `decodeInUseBitmap` |
| `src/block.rs:348–406` (`mtf_take`, `read_selectors`) | Packed-`u64` 6-byte MTF, unary selector decoding, run coalescing, past-18002 drop | `Huffman.lean`: `mtfTakeU64`, `decodeSelectorsRef`, `coalesceSelectors` |
| `src/block.rs:420–541` (`DELTA_LUT`, `read_lengths`) | 256-entry 8-bit delta-coding acceleration table + scalar fallback | `Huffman.lean`: `readOneLength`, `readLengthsRef`, `scanOneDelta`, `buildDeltaEntry` |
| `src/huff.rs:134–943` (`Huff`, `build_into`, `fill_lut`, `fill_triples`, `decode_run`, `decode_slow`) | Canonical Huffman `limit`/`base`/`perm`, 10-bit Root LUT (`K=1/2/3`), `SubLut`, `decode_slow` | `Huffman.lean`: `firstCode`, `cumCount`, `buildPerm`, `huffLimit`, `huffBase`, `HuffTable.decodeSlow`, `HuffTable.decodeRootLut1`, `packMultiEntry` |
| `src/block.rs:32–106, 207–249` (`SymBuf`, `decode_runs_inner`) | Compact `u8 + pos256` symbol staging, 50-symbol coalesced safe-overrun (`125 B`/group) | `Huffman.lean`: `SymBuf`, `decodeTableCount`, `decodeGroupsRef`, `decodeCoalescedRun_eq_decodeGroupsRef` |
| `src/mtf.rs:40–170` (`mtf_scalar`, two-level layout) | Scalar MTF + bijective base-2 RLE2 (`RUNA`/`RUNB`, `MAX_RUN_WEIGHT = 2^21`) and `[0..16)/[16..32)/[32..256)` layout | `MtfRle2.lean`: `rle2Val`, `encodeRle2`, `mtfMove`, `TwoLevelMtf`, `decodeMtfRle2` |
| `src/runs.rs:166–467` (`Runs`, `front_scalar`, `close`) | CAP-127 run-stream front (`1 ≤ w ≤ 127`), byte counts, `injective` maximal-run invariant | `MtfRle2.lean`: `closeRun`, `flattenRuns`, `RunsCapMaximal`, `decodeMtfRuns` |
| `src/lib.rs:585–636, 1532–1537` (`decode_block`, `decode_range`) | Post-MTF `orig_ptr >= n → BadOrigPtr`, `overran`-first check, handoff to `InverseBwt` | `BlockFrontEnd.lean`: `decodeBlockToBwtInput`, `decodeBlockToBwtInput_spec`, `decodeBlockToBwtInput_invertBWT_eq_walk` |

### Subtle Shipped-Code Invariants Uncovered and Proved

1. **`Bits::refill` non-underflow invariant (`src/bits.rs:36`):** `(63 - self.live) >> 3` never underflows in `refill_fast` only because `bytePos + 8 ≤ data.length → live ≤ 63` is an inductive invariant (`refill_fast` loads `floor((63 - live)/8)` bytes so `56 ≤ live' ≤ 63`; once `refill_slow` runs with `bytePos + 8 > data.length`, `bytePos` is monotone non-decreasing, so `refill_fast` is permanently unreachable). Formalized and proved in `BitReg.Inv` and `BitReg.refill_inv`.
2. **`overran`-first error precedence (`src/lib.rs:1532–1535`, `src/stream.rs:160–162, 268–275`):** `Bits` zero-pads past EOF and sets `overran` (`bit_pos > 8 * data.len()`). Every stream/range caller checks `if br.overran() { return Err(Truncated); }` *before* inspecting `Err(kind)` or `Ok(End(crc))` returned by `read_item*`. Thus truncated magic, truncated EOS CRC, or truncated `in_use16` deterministically return `ErrorKind.truncated` rather than `BadBlockMagic` or `NoSymbols`. Modeled verbatim via `parseBlockHeaderRaw` + `decodeBlockItemRef` and kernel-tested (`TestVectors.test_err_truncated_magic`).
3. **Two-stage `BadOrigPtr` validation (`src/block.rs:578` vs `src/lib.rs:596, 632`):** The header rejects `orig_ptr > 10 + max_len` early before reading `in_use`/Huffman tables; after MTF/RLE2 determines the exact block length `n`, `decode_block` rejects `orig_ptr >= n`. Both paths are modeled and kernel-tested (`test_err_badOrigPtr_header`, `test_err_badOrigPtr_postMtf`).
4. **Selectors past `MAX_SELECTORS = 18002` (`src/block.rs:390`):** Matching libbzip2 1.0.8, selectors beyond `18002` are still decoded through unary MTF and checked for `BadSelector` and `Truncated`, then dropped rather than stored (`decodeSelectorsLoop`).
5. **Incomplete and oversubscribed Huffman tables (`src/huff.rs`):** bzip2 accepts any code lengths in `1..=20` at table-build time and raises `BadHuffmanCode` only when an unmapped prefix is encountered during decoding. Both `decodeRootLut1_eq_decodeSlow` and `packMultiEntry_eq_decodeSlowMany` hold **unconditionally for every `HuffTable`** (valid, incomplete, or oversubscribed), while `firstCode_add_count_le_pow`, `canonical_prefix_free`, and `decodeSlow_canonical_roundtrip` establish prefix-freeness and exact round-trip under `KraftValid`.
6. **Automatic discharge of `Runs::injective` (`src/runs.rs:166`):** `decodeInUseBitmap_pairwise_lt` proves every decoded `seq_to_unseq` is strictly ascending (hence duplicate-free), and `decodeGroupsRef_spec` proves every decoded Huffman symbol satisfies `s < alpha` (`s ≤ eob`). Together they discharge every precondition of `decodeMtfRuns_injective_maximal` inside `decodeBlockToBwtInput_spec`, proving `RunsCapMaximal out.runs` unconditionally for every accepted bzip2 block.

---

## 3. Coverage Matrix: Proved Mathematical Theorems vs. Abstract Assumptions

| Component / Obligation | Status | Exact Lean Theorem(s) / Evidence | Remaining Abstract Assumptions / Boundaries |
|---|---|---|---|
| **MSB-first bitstream algebra** | **Proved** | `testBit_readBits`, `readBits_lt`, `readBits_add`, `readBits_div_pow`, `readBits_mod_pow`, `readBits_byte`, `readBits_be64` (`Bitstream.lean`) | None (pure mathematical bit model) |
| **Register-buffered `BitReg` vs. reference `readBits`** | **Proved** | `BitReg.atBit_inv`, `BitReg.refill_inv`, `BitReg.refill_live_ge` (`≥ 56`), `BitReg.skip_inv`, `BitReg.peek_eq_readBits`, `BitReg.bits_eq_readBits`, `BitReg.overran_iff` (`Bitstream.lean`) | Rust `u64` / `from_be_bytes` / `usize` lowering in `src/bits.rs` (assumed faithful to `Nat` mod `2^64` arithmetic) |
| **Stream header `BZh[1-9]`** | **Proved + Tested** | `parseStreamHeader_bounds` (`1 ≤ level ≤ 9`), `test_err_empty`, `test_err_notBz2`, `test_err_trailingData` (`BlockFrontEnd.lean`) | Multi-stream concatenation loop & `stream_crc` accumulation (covered by sibling backend/stream tranche) |
| **`in_use` 16×16 sparse bitmap** | **Proved** | `decodeInUseBitmap_pairwise_lt`, `decodeInUseBitmap_nodup`, `decodeInUseBitmap_len_bounds` (`1..=256`) (`MtfRle2.lean`) | `reverse_bits` + `trailing_zeros` bit-scan loop lowering in `src/block.rs:589–596` |
| **Selector MTF (`u64` packed) & run coalescing** | **Proved** | `mtfTakeU64_eq_mtfMove`, `expandSelectorRuns_coalesce`, `decodeSelectorsRef_bounds` (`Huffman.lean`) | Fixed-capacity `scratch.runs` buffer / `used_groups` bitmask skip for unused tables in `src/block.rs:634` |
| **Delta-coded Huffman lengths & `DELTA_LUT`** | **Proved** | `deltaEntry_step_sound`, `deltaEntry_eq_readLengthsRef`, `readLengthsRef_length`, `readLengthsRef_bounds` (`Huffman.lean`, `BlockFrontEnd.lean`) | Compile-time `const DELTA_LUT: [DeltaEntry; 256]` table initialization & `i8` signed offset arithmetic in `src/block.rs:420–486` |
| **Canonical Huffman construction & prefix-freeness** | **Proved** | `buildPerm_perm`, `buildPerm_getElem_eq`, `firstCode_mul_pow_eq_partial_kraft`, `firstCode_add_count_le_pow`, `canonicalCode_lt_pow`, `canonical_prefix_free`, `decodeSlow_canonical_roundtrip` (`Huffman.lean`) | — |
| **10-bit Root LUT (`K=1`, `K=2`, `K=3`) + `SubLut` equivalence** | **Proved** | `decodeRootLut1_eq_decodeSlow`, `packMultiEntry_eq_decodeSlowMany` (`Huffman.lean`) | Concrete 32-bit bit-packed `u32` entry encoding (`SYM_MASK`/`LEN_MASK`/`SUB_PTR`), `SUB_CAP = 1024` budget allocator (`Patches`), and `PAIR_GATE_SEL`/`TRIPLE_GATE_SEL` gates in `src/huff.rs` |
| **50-symbol group coalescing & safe-overrun margin (`125 B`/group)** | **Proved** | `decodeSlow_bit_bound` (`≤ 20` bits), `decodeTableCount_bit_bound` (`≤ 20*n`), `group_max_bits_eq_125_bytes` (`20*50*m = 8*125*m`), `decodeTableCount_add`, `decodeCoalescedRun_eq_decodeGroupsRef`, `decodeGroupsRef_spec` (`Huffman.lean`, `BlockFrontEnd.lean`) | `run_syms <= 4096` chunking + `16 B` register-refill slack in `src/block.rs:226` |
| **Compact `SymBuf` (`u8 + pos256`) staging** | **Proved** | `symBuf_pushNonEob_toSyms` (`Huffman.lean`) | `Vec<u8>`/`Vec<u32>` slice iteration & `u16` conversion in `src/block.rs:32–106` |
| **Bijective base-2 RLE2 & MTF algebra** | **Proved** | `rle2Accum_eq`, `rle2Val_encodeRle2`, `encodeRle2_rle2Val`, `rle2Val_bound_maxRunWeight` (`≤ 4,194,302 < 2^32`), `mtfMove_perm`, `mtfMove_nodup`, `mtfMove_map`, `twoLevelMtfMove_eq_mtfMove`, `mtfDecode_mtfEncode` (`MtfRle2.lean`) | AVX2 intrinsic lowering (`mtf_avx2`, `front_avx2`), `mtf_checkpoints_scalar`/`avx2` checkpoint sampling (`src/mtf.rs`), and `runs::ranks` direct queue emission (`src/runs/ranks.rs`, `settled-ranks` feature) |
| **CAP-127 `Runs` front vs. scalar MTF column** | **Proved** | `decodeMtfRuns_eq_decodeMtfRle2`, `decodeMtfRle2_length_le`, `runsByteCount_eq_count_flatten`, `decodeMtfRuns_injective_maximal` (`MtfRle2.lean`) | `runs::takes_runs` dispatch heuristic (`src/runs.rs`) |
| **End-to-end Front-End → `LeanBwt.invertBWT` composition** | **Proved** | `decodeBlockToBwtInput_spec`, `decodeBlockToBwtInput_invertBWT_eq_walk`, `decodeBlockToBwtInput_bwt_roundtrip` (`BlockFrontEnd.lean`) | Downstream RLE1 + CRC32 + stream framing, concrete Open/Cells/Fallback/Cooperative engine equivalence, speculative scan/recovery, and deferred exact-length parallel placement (disjoint sibling tranches) |
| **Real `bzip2` & malformed-input vectors** | **Kernel-verified (`rfl`)** | 5 real `bz2.compress` vectors (`hello`, `banana`, `aaaaaaabbbbbbb`, `abracadabra`, empty) + 17 error-kind vectors covering all front-end `ErrorKind` variants (`BlockFrontEnd.lean`) | Larger multi-block / multi-table (>50 symbol) empirical fuzzing remains in Rust test suite (`src/block.rs`, `tests/`) |

---

## 4. Verification Record

- **Lean modules added (4,713 lines, 157 proved theorems, 0 `sorry`, 0 `admit`, 0 custom `axiom`):**
  - `research/lean-bwt/LeanBwt/FrontEnd/Errors.lean` (105 lines)
  - `research/lean-bwt/LeanBwt/FrontEnd/Bitstream.lean` (630 lines, 33 theorems)
  - `research/lean-bwt/LeanBwt/FrontEnd/MtfRle2.lean` (1,253 lines, 50 theorems)
  - `research/lean-bwt/LeanBwt/FrontEnd/Huffman.lean` (1,888 lines, 37 theorems)
  - `research/lean-bwt/LeanBwt/FrontEnd/BlockFrontEnd.lean` (837 lines, 37 theorems including 22 kernel-checked `rfl` test vectors)
- **Full `lake build` (`research/lean-bwt`):** `Build completed successfully (1939 jobs)` with 0 errors and 0 warnings in all new modules; all existing `LeanBwt` proofs retained untouched.
- **Axiom audit (`#print axioms`):** Every major theorem across `Bitstream`, `MtfRle2`, `Huffman`, `BlockFrontEnd`, and `TestVectors` depends strictly on standard Lean axioms (`[propext, Classical.choice, Quot.sound]`, or no axioms at all for `BitReg.overran_iff`).
- **Lean docs check:** `python3 -m unittest docs/scripts/test_build_lean_docs.py` passed (5/5 tests OK) and `docs/scripts/build_lean_docs.py` succeeded over the full module tree.
