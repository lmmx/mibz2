#!/usr/bin/env python3
"""Typed DSL specification for the external/literature primitive catalogue.

Design invariants:
- ZERO hand-defined fused primitives. Every primitive is atomic.
- Every primitive declares a static TraversalSpec (sequence_id, direction,
  granularity, is_barrier, read_set, write_set) used by synth/fusion.py to
  mechanically propose valid same-sequence same-order fusions.
- Every primitive declares its FusionState transition for the Pass 1 -> induction
  boundary (Closed | RunStream | RunStreamWithThinOrder) and stage tags.
- Full provenance (project/paper, exact source/commit, verified licence).
- Pure Python reference semantics execute on small arrays/blocks for bottom-up
  observational-equivalence synthesis and exhaustive correctness verification.
"""
from __future__ import annotations

from dataclasses import dataclass, field
from enum import Enum
from typing import Any, Callable


class FusionState(Enum):
    """Exact 3-state boundary interface from docs/journal/2026-12-20-bulk-operation-synthesis.md."""

    CLOSED = "Closed"
    RUN_STREAM = "RunStream"
    RUN_STREAM_WITH_THIN_ORDER = "RunStreamWithThinOrder"


@dataclass(frozen=True)
class TraversalSpec:
    """Static traversal metadata governing automatic fusion (Phase 5 rule)."""

    sequence_id: str  # e.g. "bitstream", "mtf_syms", "runs", "rows", "u32_stream", "bytes", "none"
    direction: str  # "forward" | "backward" | "random" | "none"
    granularity: str  # "bit" | "sym" | "run" | "row" | "elem" | "byte" | "word64" | "block"
    is_barrier: bool  # True for global sorts, transposes, materialisation barriers, random gathers
    read_set: tuple[str, ...] = ()
    write_set: tuple[str, ...] = ()

    def can_fuse_with(self, other: "TraversalSpec") -> bool:
        """Two primitives may fuse iff they traverse the same sequence in the same order
        with compatible granularity and no barrier on either side."""
        if self.is_barrier or other.is_barrier:
            return False
        if self.sequence_id == "none" or other.sequence_id == "none":
            return False
        return (
            self.sequence_id == other.sequence_id
            and self.direction == other.direction
            and self.direction in ("forward", "backward")
            and self.granularity == other.granularity
        )


@dataclass(frozen=True)
class Provenance:
    project: str
    source: str
    licence: str
    commit_or_year: str


@dataclass(frozen=True)
class PrimitiveSpec:
    id: str
    name: str
    stages: tuple[str, ...]
    inputs: tuple[tuple[str, str], ...]
    outputs: tuple[tuple[str, str], ...]
    unit: str
    traversal: TraversalSpec
    fusion_in: tuple[FusionState, ...]
    fusion_out: FusionState
    provenance: Provenance
    dead_end_note: str = "clear"
    lean_spec: str = ""
    rust_fn: str = ""
    writes_per_unit: int = 0  # used for work-deletion vs write-relocation accounting
    reads_per_unit: int = 0
    branches_per_unit: float = 0.0
    reference_impl: Callable[..., Any] | None = field(default=None, repr=False, compare=False)


# ---------------------------------------------------------------------------
# Pure Python executable reference semantics (small exhaustive verification)
# ---------------------------------------------------------------------------

def ref_bigram_histogram(ll: list[int], bucket1: list[int]) -> list[int]:
    """Count (first_col_sym, last_col_sym) bigrams across F-buckets."""
    counts = [0] * (256 * 256)
    n = len(ll)
    for c in range(256):
        lo = bucket1[c]
        hi = bucket1[c + 1] if c + 1 < 256 else n
        for r in range(lo, hi):
            counts[(c << 8) | ll[r]] += 1
    return counts


def ref_transpose_256(mat: list[int]) -> list[int]:
    out = [0] * len(mat)
    side = int(round(len(mat) ** 0.5))
    for i in range(side):
        for j in range(side):
            out[j * side + i] = mat[i * side + j]
    return out


def ref_exclusive_prefix_sum(xs: list[int]) -> tuple[list[int], int]:
    out: list[int] = []
    acc = 0
    for x in xs:
        out.append(acc)
        acc += x
    return out, acc


def ref_inclusive_prefix_sum(xs: list[int]) -> list[int]:
    out: list[int] = []
    acc = 0
    for x in xs:
        acc += x
        out.append(acc)
    return out


def ref_prefix_bigrams_nz(xs: list[int], start: int = 0) -> tuple[list[int], int, int]:
    out: list[int] = []
    mask = 0
    acc = start
    for i, x in enumerate(xs):
        out.append(acc)
        if x != 0:
            mask |= 1 << (i & 63)
        acc += x
    return out, acc, mask


def ref_first_symbols_coarse(bucket1: list[int], n: int, shift: int = 5) -> tuple[list[int], list[int]]:
    """Build coarse table (one byte per 2^shift rows) and symbol_ends."""
    size = (n >> shift) + 1 if n > 0 else 1
    first = [0] * size
    ends = [0] * 256
    c = 0
    for sym in range(256):
        lo = bucket1[sym]
        hi = bucket1[sym + 1] if sym + 1 < 256 else n
        ends[sym] = hi
        if hi > lo:
            while c < size and (c << shift) < hi:
                first[c] = sym
                c += 1
    return first, ends


def ref_lookup_first_symbol(first: list[int], ends: list[int], row: int, shift: int = 5) -> int:
    c = first[row >> shift]
    while c < 255 and ends[c] <= row:
        c += 1
    return c


def ref_bipsi_symbol_rows(ll: list[int], counts: list[int]) -> list[int]:
    """Compute packed (psi^2(row) << 8) | F(psi(row)) for 0-based cyclic BWT."""
    n = len(ll)
    b1 = [0] * 256
    s = 0
    for c in range(256):
        b1[c] = s
        s += counts[c]
    # lf[i] = row in F corresponding to L[i]
    cur = list(b1)
    lf = [0] * n
    for i, ch in enumerate(ll):
        lf[i] = cur[ch]
        cur[ch] += 1
    psi = [0] * n
    for i, r in enumerate(lf):
        psi[r] = i
    # F byte at row r
    f_byte = [0] * n
    for c in range(256):
        lo = b1[c]
        hi = lo + counts[c]
        for r in range(lo, hi):
            f_byte[r] = c
    out = [0] * n
    for r in range(n):
        p1 = psi[r]
        p2 = psi[p1]
        out[r] = (p2 << 8) | f_byte[p1]
    return out


def ref_segmented_scan_add(vals: list[int], heads: list[bool]) -> list[int]:
    """Inclusive head-flagged segmented prefix sum (Blelloch 1990)."""
    out: list[int] = []
    acc = 0
    for v, h in zip(vals, heads):
        acc = v if h else acc + v
        out.append(acc)
    return out


def ref_stream_compact(vals: list[int], mask: list[bool]) -> list[int]:
    """Stable filter_pack keeping elements where mask[i] is True."""
    return [v for v, m in zip(vals, mask) if m]


def ref_bitmask_to_indices(mask: int, base: int = 0) -> list[int]:
    out: list[int] = []
    m = mask & ((1 << 64) - 1)
    while m:
        lsb = m & -m
        out.append(base + (lsb.bit_length() - 1))
        m ^= lsb
    return out


def ref_prefix_xor_64(mask: int) -> int:
    m = mask & ((1 << 64) - 1)
    out = 0
    acc = 0
    for bit in range(64):
        acc ^= (m >> bit) & 1
        out |= acc << bit
    return out


def ref_nibble_classify(data: bytes, lo_lut: list[int], hi_lut: list[int]) -> list[int]:
    return [lo_lut[b & 0xF] & hi_lut[b >> 4] for b in data]


def ref_rank512(words: list[int], bit_idx: int) -> int:
    """Count 1-bits strictly before bit_idx."""
    w_idx = bit_idx >> 6
    b_off = bit_idx & 63
    total = sum(int(words[i]).bit_count() for i in range(min(w_idx, len(words))))
    if w_idx < len(words) and b_off > 0:
        total += (words[w_idx] & ((1 << b_off) - 1)).bit_count()
    return total


def ref_select64(word: int, k: int) -> int:
    """Return 0-based index of the k-th (0-indexed) set bit in 64-bit word, or 64 if absent."""
    cnt = 0
    for i in range(64):
        if (word >> i) & 1:
            if cnt == k:
                return i
            cnt += 1
    return 64


def ref_wavelet_matrix_step(bits: list[int], zero_count: int, pos: int) -> tuple[int, int]:
    """Single wavelet-matrix level transition: (bit, next_pos)."""
    b = bits[pos]
    ones_before = sum(bits[:pos])
    if b == 0:
        return 0, pos - ones_before
    return 1, zero_count + ones_before


def ref_streamvbyte_pack(vals: list[int]) -> tuple[bytes, bytes]:
    keys: list[int] = []
    data = bytearray()
    for i in range(0, len(vals), 4):
        chunk = vals[i : i + 4]
        key = 0
        for j, v in enumerate(chunk):
            v32 = v & 0xFFFFFFFF
            if v32 <= 0xFF:
                code, nb = 0, 1
            elif v32 <= 0xFFFF:
                code, nb = 1, 2
            elif v32 <= 0xFFFFFF:
                code, nb = 2, 3
            else:
                code, nb = 3, 4
            key |= code << (2 * j)
            data.extend(v32.to_bytes(nb, "little"))
        keys.append(key)
    return bytes(keys), bytes(data)


def ref_streamvbyte_unpack(keys: bytes, data: bytes, count: int) -> list[int]:
    out: list[int] = []
    pos = 0
    for i in range(count):
        code = (keys[i >> 2] >> (2 * (i & 3))) & 3
        nb = code + 1
        out.append(int.from_bytes(data[pos : pos + nb], "little"))
        pos += nb
    return out


def ref_merge_sorted(a: list[int], b: list[int]) -> list[int]:
    i = j = 0
    out: list[int] = []
    while i < len(a) and j < len(b):
        if a[i] <= b[j]:
            out.append(a[i])
            i += 1
        else:
            out.append(b[j])
            j += 1
    out.extend(a[i:])
    out.extend(b[j:])
    return out


def ref_kway_multisplit(keys: list[int], n_buckets: int) -> tuple[list[int], list[int]]:
    counts = [0] * n_buckets
    for k in keys:
        counts[k] += 1
    offsets, _ = ref_exclusive_prefix_sum(counts)
    cursors = list(offsets)
    out = [0] * len(keys)
    for k in keys:
        out[cursors[k]] = k
        cursors[k] += 1
    return offsets, out


def ref_mtf_shift(state: list[int], idx: int) -> int:
    sym = state[idx]
    for j in range(idx, 0, -1):
        state[j] = state[j - 1]
    state[0] = sym
    return sym


def ref_rle1_quartet_mask(data: bytes) -> list[int]:
    """Return positions i where data[i..i+4] are all equal bytes."""
    out: list[int] = []
    for i in range(max(0, len(data) - 3)):
        if data[i] == data[i + 1] == data[i + 2] == data[i + 3]:
            out.append(i)
    return out


def ref_fse_step(state: int, bit_val: int, state_sym: list[int], state_bits: list[int], state_base: list[int]) -> tuple[int, int]:
    sym = state_sym[state]
    nb = state_bits[state]
    low = bit_val & ((1 << nb) - 1) if nb > 0 else 0
    return sym, state_base[state] + low


def ref_pointer_jump(next_arr: list[int]) -> list[int]:
    return [next_arr[x] for x in next_arr]


def ref_pdep64(src: int, mask: int) -> int:
    res = 0
    k = 0
    for i in range(64):
        if (mask >> i) & 1:
            if (src >> k) & 1:
                res |= 1 << i
            k += 1
    return res


def ref_pext64(src: int, mask: int) -> int:
    res = 0
    k = 0
    for i in range(64):
        if (mask >> i) & 1:
            if (src >> i) & 1:
                res |= 1 << k
            k += 1
    return res


def ref_classify_thick_run(widths: list[int], limit: int = 16) -> list[bool]:
    return [w > limit for w in widths]


def ref_thin_run_counts(syms: list[int], widths: list[int], limit: int = 16) -> list[int]:
    counts = [0] * 256
    for c, w in zip(syms, widths):
        if w <= limit:
            counts[c] += w
    return counts


def ref_emit_gap_profile(widths: list[int], limit: int = 16) -> list[int]:
    gaps: list[int] = []
    cur = 0
    for w in widths:
        if w <= limit:
            cur += w
        else:
            gaps.append(cur)
            cur = 0
    gaps.append(cur)
    return gaps


def ref_emit_thin_order(syms: list[int], widths: list[int], limit: int = 16) -> list[tuple[int, int]]:
    return [(c, w) for c, w in zip(syms, widths) if w <= limit]


# ---------------------------------------------------------------------------
# Complete atomic primitive catalogue (32 clean-room primitives, ZERO hand-fused)
# ---------------------------------------------------------------------------

def build_catalogue() -> list[PrimitiveSpec]:
    CLOSED_ONLY = (FusionState.CLOSED,)
    ANY_FS = (FusionState.CLOSED, FusionState.RUN_STREAM, FusionState.RUN_STREAM_WITH_THIN_ORDER)
    RUN_OPEN = (FusionState.RUN_STREAM, FusionState.RUN_STREAM_WITH_THIN_ORDER)

    return [
        # --- Huffman ---
        PrimitiveSpec(
            id="libdeflate_two_level_huff",
            name="Two-level root+subtable Huffman lookup (BMI2 bzhi/shrx)",
            stages=("huffman",),
            inputs=(("bits", "bitstream"), ("root_lut", "u32[1024]"), ("sub_lut", "u32[]")),
            outputs=(("syms", "u8[]"),),
            unit="huff_sym",
            traversal=TraversalSpec("bitstream", "forward", "sym", False, ("bits",), ("syms",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libdeflate", "lib/decompress_template.h, lib/x86/decompress_impl.h", "MIT", "01c8a30f"),
            dead_end_note="rows 18,43,70: B=10 fits 32 KiB L1d across 6 active groups",
            lean_spec="LeanBwt.Primitives.huffTwoLevelSpec",
            rust_fn="huff_two_level_decode",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.02,
        ),
        PrimitiveSpec(
            id="libdeflate_bmi2_bit_extract",
            name="Branchless BMI2 bit-buffer extract & refill (bzhi + shrx)",
            stages=("huffman",),
            inputs=(("bitbuf", "u64"), ("nbits", "u32")),
            outputs=(("val", "u32"),),
            unit="huff_sym",
            traversal=TraversalSpec("bitstream", "forward", "bit", False, ("bitbuf",), ("val",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libdeflate", "lib/x86/decompress_impl.h (EXTRACT_VARBITS)", "MIT", "01c8a30f"),
            dead_end_note="row 175: V2 shrx alone neutral inside 4-step batch",
            lean_spec="LeanBwt.Primitives.extractBits",
            rust_fn="bmi2_bit_extract_batch",
            reads_per_unit=0, writes_per_unit=0, branches_per_unit=0.0,
        ),
        PrimitiveSpec(
            id="zstd_huf_4x1_interleaved",
            name="4-stream interleaved single-symbol Huffman decode",
            stages=("huffman",),
            inputs=(("streams", "bitstream[4]"), ("dtable", "u16[1024]")),
            outputs=(("syms", "u8[]"),),
            unit="huff_sym",
            traversal=TraversalSpec("bitstream", "forward", "sym", True, ("streams",), ("syms",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("zstd", "lib/decompress/huf_decompress.c (HUF_decompress4X1)", "BSD-3-Clause", "6b69fd7c"),
            dead_end_note="row 108: AVX2 gather slower; scalar 4-stream avoids gather",
            lean_spec="LeanBwt.Primitives.huff4x1Spec",
            rust_fn="huff_4x1_interleaved",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.05,
        ),
        PrimitiveSpec(
            id="zstd_huf_dtable_x2_step",
            name="2-symbol packed Huffman DTableX2 lookup (4B/entry)",
            stages=("huffman",),
            inputs=(("bits", "bitstream"), ("dtable_x2", "u32[1024]")),
            outputs=(("syms", "u8[]"),),
            unit="huff_sym",
            traversal=TraversalSpec("bitstream", "forward", "sym", False, ("bits",), ("syms",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("zstd", "lib/decompress/huf_decompress.c (HUF_DEltX2)", "BSD-3-Clause", "6b69fd7c"),
            dead_end_note="rows 18,43,70,98: 4 KiB/group fits L1d; compares vs repo K=3",
            lean_spec="LeanBwt.Primitives.huffDTableX2Spec",
            rust_fn="huff_dtable_x2_decode",
            reads_per_unit=1, writes_per_unit=2, branches_per_unit=0.04,
        ),
        PrimitiveSpec(
            id="zstd_fse_tans_step",
            name="FSE / tANS packed table-state decode step",
            stages=("huffman", "mtf-and-runs"),
            inputs=(("state", "u32"), ("bits", "bitstream"), ("dtable", "FseEntry[]")),
            outputs=(("syms", "u8[]"), ("next_state", "u32")),
            unit="huff_sym",
            traversal=TraversalSpec("bitstream", "forward", "sym", False, ("bits", "dtable"), ("syms",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("zstd", "lib/common/fse.h (FSE_decodeSymbolFast)", "BSD-3-Clause", "6b69fd7c"),
            lean_spec="LeanBwt.Primitives.fseStep",
            rust_fn="fse_tans_decode_stream",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_fse_step,
        ),
        # --- MTF & Runs ---
        PrimitiveSpec(
            id="avx2_mtf_front_shift_32",
            name="AVX2 branchless 3-shuffle 32-byte MTF front-shift",
            stages=("mtf-and-runs",),
            inputs=(("syms", "u8[]"), ("state", "u8[256]")),
            outputs=(("out", "u8[]"),),
            unit="mtf_run",
            traversal=TraversalSpec("mtf_syms", "forward", "sym", False, ("syms",), ("out",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("AVX2 idiom / repo", "vpshufb+vpalignr+vpblendvb (dead-end row 140 V3)", "clean-room idiom", "2026"),
            dead_end_note="row 140: -17% MCA on Skylake/Comet Lake; unmeasured on i9-10900K",
            lean_spec="LeanBwt.Primitives.mtfShift",
            rust_fn="avx2_mtf_front_shift_32",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.02,
            reference_impl=ref_mtf_shift,
        ),
        PrimitiveSpec(
            id="avx2_rle2_zero_run_scan",
            name="AVX2 vpmovmskb+tzcnt zero-run (RLE2) scanner",
            stages=("mtf-and-runs", "pass-1"),
            inputs=(("data", "u8[]"),),
            outputs=(("run_lens", "u32[]"),),
            unit="byte",
            traversal=TraversalSpec("mtf_syms", "forward", "byte", False, ("data",), ("run_lens",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.RUN_STREAM,
            provenance=Provenance("AVX2/BMI1 idiom", "vpcmpeqb + vpmovmskb + tzcnt", "clean-room idiom", "2026"),
            lean_spec="LeanBwt.Primitives.zeroRunScan",
            rust_fn="avx2_zero_run_scan",
            reads_per_unit=1, writes_per_unit=0, branches_per_unit=0.03,
        ),
        # --- Pass 1 / Run-stream / Prefix / Compaction ---
        PrimitiveSpec(
            id="simdjson_bitmask_to_index_tzcnt",
            name="Unrolled bitmask-to-index extraction (tzcnt + blsr)",
            stages=("pass-1", "mtf-and-runs", "settle"),
            inputs=(("masks", "u64[]"),),
            outputs=(("indices", "u32[]"),),
            unit="word64",
            traversal=TraversalSpec("runs", "forward", "run", False, ("masks",), ("indices",)),
            fusion_in=ANY_FS,
            fusion_out=FusionState.RUN_STREAM,
            provenance=Provenance("simdjson", "haswell/bitmanipulation.h, json_structural_indexer.h", "Apache-2.0", "3964a5a2"),
            lean_spec="LeanBwt.Primitives.bitmaskToIndices",
            rust_fn="simdjson_bitmask_to_indices",
            reads_per_unit=1, writes_per_unit=4, branches_per_unit=0.25,
            reference_impl=ref_bitmask_to_indices,
        ),
        PrimitiveSpec(
            id="simdjson_prefix_xor_clmul",
            name="128-bit PCLMULQDQ carryless prefix-XOR parity",
            stages=("pass-1", "mtf-and-runs", "settle"),
            inputs=(("masks", "u64[]"),),
            outputs=(("parities", "u64[]"),),
            unit="word64",
            traversal=TraversalSpec("runs", "forward", "word64", False, ("masks",), ("parities",)),
            fusion_in=ANY_FS,
            fusion_out=FusionState.RUN_STREAM,
            provenance=Provenance("simdjson", "haswell/bitmask.h (prefix_xor)", "Apache-2.0", "3964a5a2"),
            dead_end_note="row 148: uses 128-bit PCLMULQDQ (supported on Comet Lake i9)",
            lean_spec="LeanBwt.Primitives.prefixXor64",
            rust_fn="simdjson_prefix_xor_clmul",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_prefix_xor_64,
        ),
        PrimitiveSpec(
            id="simdjson_nibble_vpshufb_classify",
            name="Two-nibble vpshufb parallel byte-class classifier",
            stages=("pass-1", "mtf-and-runs", "settle"),
            inputs=(("bytes", "u8[]"), ("lo_lut", "u8[16]"), ("hi_lut", "u8[16]")),
            outputs=(("classes", "u8[]"),),
            unit="byte",
            traversal=TraversalSpec("bytes", "forward", "byte", False, ("bytes",), ("classes",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("simdjson", "Langdale & Lemire VLDB 2019; haswell/simd.h", "Apache-2.0", "3964a5a2"),
            lean_spec="LeanBwt.Primitives.nibbleClassify",
            rust_fn="simdjson_nibble_classify",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_nibble_classify,
        ),
        PrimitiveSpec(
            id="pass1_classify_thick_runs",
            name="Classify maximal runs into thick (w>LIMIT) mask",
            stages=("pass-1",),
            inputs=(("widths", "u32[]"),),
            outputs=(("is_thick", "bool[]"),),
            unit="mtf_run",
            traversal=TraversalSpec("runs", "forward", "run", False, ("widths",), ("is_thick",)),
            fusion_in=ANY_FS,
            fusion_out=FusionState.RUN_STREAM_WITH_THIN_ORDER,
            provenance=Provenance("mibz2/synthesis", "Pass 1 run predicate (LIMIT=16)", "Apache-2.0/MIT", "2026"),
            lean_spec="LeanBwt.Primitives.classifyThick",
            rust_fn="pass1_classify_thick_runs",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_classify_thick_run,
        ),
        PrimitiveSpec(
            id="pass1_accum_gap_profile",
            name="Accumulate induction gap profile (incl. zero-width gaps)",
            stages=("pass-1", "induction"),
            inputs=(("widths", "u32[]"),),
            outputs=(("gap_profile", "u32[]"),),
            unit="mtf_run",
            traversal=TraversalSpec("runs", "forward", "run", False, ("widths",), ("gap_profile",)),
            fusion_in=ANY_FS,
            fusion_out=FusionState.RUN_STREAM,
            provenance=Provenance("mibz2/synthesis", "LeanBwt.Observability.Pass1Induction", "Apache-2.0/MIT", "2026"),
            lean_spec="LeanBwt.Primitives.gapProfile",
            rust_fn="pass1_accum_gap_profile",
            reads_per_unit=1, writes_per_unit=0, branches_per_unit=0.05,
            reference_impl=ref_emit_gap_profile,
        ),
        PrimitiveSpec(
            id="pass1_emit_thin_order",
            name="Emit wiring thin-run stream in original domain order",
            stages=("pass-1", "wiring"),
            inputs=(("syms", "u8[]"), ("widths", "u32[]")),
            outputs=(("thin_order", "(u8,u32)[]"),),
            unit="mtf_run",
            traversal=TraversalSpec("runs", "forward", "run", False, ("syms", "widths"), ("thin_order",)),
            fusion_in=(FusionState.CLOSED, FusionState.RUN_STREAM_WITH_THIN_ORDER),
            fusion_out=FusionState.RUN_STREAM_WITH_THIN_ORDER,
            provenance=Provenance("mibz2/synthesis", "LeanBwt.Observability.Pass1Induction", "Apache-2.0/MIT", "2026"),
            lean_spec="LeanBwt.Primitives.thinOrder",
            rust_fn="pass1_emit_thin_order",
            reads_per_unit=2, writes_per_unit=1, branches_per_unit=0.05,
            reference_impl=ref_emit_thin_order,
        ),
        PrimitiveSpec(
            id="pass1_thin_symbol_hist",
            name="Histogram thin-run symbol weights (w <= LIMIT)",
            stages=("pass-1", "induction"),
            inputs=(("syms", "u8[]"), ("widths", "u32[]")),
            outputs=(("thin_counts", "u32[256]"),),
            unit="mtf_run",
            traversal=TraversalSpec("runs", "forward", "run", False, ("syms", "widths"), ("thin_counts",)),
            fusion_in=ANY_FS,
            fusion_out=FusionState.RUN_STREAM_WITH_THIN_ORDER,
            provenance=Provenance("mibz2/synthesis", "LeanBwt.RankGaps.thinCounts", "Apache-2.0/MIT", "2026"),
            lean_spec="LeanBwt.Primitives.thinCounts",
            rust_fn="pass1_thin_symbol_hist",
            reads_per_unit=2, writes_per_unit=1, branches_per_unit=0.05,
            reference_impl=ref_thin_run_counts,
        ),
        PrimitiveSpec(
            id="dp_stream_compact_vpshufb_u8",
            name="AVX2 u8 stream compaction (256-entry pshufb LUT)",
            stages=("pass-1", "settle", "induction"),
            inputs=(("vals", "u8[]"), ("mask", "u64[]")),
            outputs=(("packed", "u8[]"),),
            unit="byte",
            traversal=TraversalSpec("bytes", "forward", "byte", False, ("vals", "mask"), ("packed",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("data-parallel / Lemire", "256x8B/16B pshufb compress LUT + popcnt", "public literature", "2020"),
            lean_spec="LeanBwt.Primitives.filterPack",
            rust_fn="dp_compact_vpshufb_u8",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_stream_compact,
        ),
        PrimitiveSpec(
            id="dp_stream_compact_vpermd_u32",
            name="AVX2 u32 stream compaction (256-entry vpermd LUT)",
            stages=("pass-1", "induction", "wiring"),
            inputs=(("vals", "u32[]"), ("mask", "u64[]")),
            outputs=(("packed", "u32[]"),),
            unit="mtf_run",
            traversal=TraversalSpec("runs", "forward", "run", False, ("vals", "mask"), ("packed",)),
            fusion_in=RUN_OPEN + CLOSED_ONLY,
            fusion_out=FusionState.RUN_STREAM,
            provenance=Provenance("data-parallel / AVX2", "256x8x4B vpermd compressstore emulation", "public literature", "2020"),
            lean_spec="LeanBwt.Primitives.filterPack",
            rust_fn="dp_compact_vpermd_u32",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_stream_compact,
        ),
        PrimitiveSpec(
            id="fastpfor_simd_prefix_sum_u32",
            name="AVX2 SIMD exclusive/inclusive prefix sum (u32)",
            stages=("pass-1", "induction", "wiring", "fallback-bwt"),
            inputs=(("vals", "u32[]"),),
            outputs=(("prefix", "u32[]"),),
            unit="mtf_run",
            traversal=TraversalSpec("runs", "forward", "run", False, ("vals",), ("prefix",)),
            fusion_in=ANY_FS,
            fusion_out=FusionState.RUN_STREAM,
            provenance=Provenance("FastPFor", "Lemire & Boytsov SPE 2015; headers/deltautil.h", "Apache-2.0", "f6afa889"),
            lean_spec="LeanBwt.Primitives.prefixSum",
            rust_fn="fastpfor_prefix_sum_u32",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_exclusive_prefix_sum,
        ),
        PrimitiveSpec(
            id="libsais_prefix_bigrams_simd",
            name="SIMD 16-lane prefix sum with non-zero bitmask",
            stages=("pass-1", "wiring", "fallback-bwt"),
            inputs=(("counts", "u32[]"),),
            outputs=(("starts", "u32[]"), ("nz_mask", "u64[]")),
            unit="mtf_run",
            traversal=TraversalSpec("u32_stream", "forward", "elem", False, ("counts",), ("starts", "nz_mask")),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libsais", "src/libsais.c (libsais_unbwt_prefix_bigrams)", "Apache-2.0 WITH LLVM-exception", "9dfb3270"),
            lean_spec="LeanBwt.Primitives.prefixBigramsNz",
            rust_fn="libsais_prefix_bigrams_simd",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.06,
            reference_impl=ref_prefix_bigrams_nz,
        ),
        PrimitiveSpec(
            id="dp_segmented_scan_add",
            name="Head-flagged segmented prefix sum (Blelloch)",
            stages=("pass-1", "induction", "wiring"),
            inputs=(("vals", "u32[]"), ("heads", "bool[]")),
            outputs=(("seg_sums", "u32[]"),),
            unit="mtf_run",
            traversal=TraversalSpec("runs", "forward", "run", False, ("vals", "heads"), ("seg_sums",)),
            fusion_in=ANY_FS,
            fusion_out=FusionState.RUN_STREAM,
            provenance=Provenance("Blelloch 1990", "Vector Models for Data-Parallel Computing (MIT Press)", "public literature", "1990"),
            lean_spec="LeanBwt.Primitives.segmentedScanAdd",
            rust_fn="dp_segmented_scan_add",
            reads_per_unit=2, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_segmented_scan_add,
        ),
        PrimitiveSpec(
            id="libcubwt_tiled_histogram_scan",
            name="4-way bank-free tiled histogram + chunk prefix scan",
            stages=("pass-1", "wiring", "fallback-bwt"),
            inputs=(("bytes", "u8[]"),),
            outputs=(("counts", "u32[256]"), ("offsets", "u32[256]")),
            unit="byte",
            traversal=TraversalSpec("bytes", "forward", "byte", False, ("bytes",), ("counts",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libcubwt (algo only)", "libcubwt.cu; Merrill & Garland 2016 look-back scan", "Apache-2.0 (algo)", "aa386cbb"),
            lean_spec="LeanBwt.Primitives.histogram",
            rust_fn="libcubwt_tiled_histogram_u8",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
        ),
        PrimitiveSpec(
            id="streamvbyte_pack_vpshufb",
            name="StreamVByte 2-bit tag vpshufb 4x-u32 pack",
            stages=("pass-1", "induction", "wiring"),
            inputs=(("vals", "u32[]"),),
            outputs=(("keys", "u8[]"), ("data", "u8[]")),
            unit="mtf_run",
            traversal=TraversalSpec("u32_stream", "forward", "elem", False, ("vals",), ("keys", "data")),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("streamvbyte", "src/streamvbyte_x64_encode.c", "Apache-2.0", "08954999"),
            lean_spec="LeanBwt.Primitives.svbPack",
            rust_fn="streamvbyte_pack",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_streamvbyte_pack,
        ),
        PrimitiveSpec(
            id="streamvbyte_unpack_vpshufb",
            name="StreamVByte 2-bit tag vpshufb 4x-u32 unpack",
            stages=("pass-1", "induction", "wiring", "spelling"),
            inputs=(("keys", "u8[]"), ("data", "u8[]")),
            outputs=(("vals", "u32[]"),),
            unit="mtf_run",
            traversal=TraversalSpec("u32_stream", "forward", "elem", False, ("keys", "data"), ("vals",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("streamvbyte", "src/streamvbyte_decode.c", "Apache-2.0", "08954999"),
            lean_spec="LeanBwt.Primitives.svbUnpack",
            rust_fn="streamvbyte_unpack",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_streamvbyte_unpack,
        ),
        PrimitiveSpec(
            id="fastpfor_simd_bp128_unpack",
            name="SIMD-BP128 fixed-width 8-bit/16-bit frame unpack",
            stages=("pass-1", "wiring", "spelling"),
            inputs=(("packed", "u8[]"),),
            outputs=(("vals", "u32[]"),),
            unit="mtf_run",
            traversal=TraversalSpec("u32_stream", "forward", "elem", False, ("packed",), ("vals",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("FastPFor", "Lemire & Boytsov SPE 2015; headers/simdbitpacking.h", "Apache-2.0", "f6afa889"),
            lean_spec="LeanBwt.Primitives.bp128Unpack",
            rust_fn="fastpfor_bp128_unpack",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
        ),
        # --- Induction / Rank-Select / Partition / Merge ---
        PrimitiveSpec(
            id="succinct_rank512_popcnt",
            name="512-bit/64-bit POPCNT rank directory (Vigna rank9-style)",
            stages=("induction", "wiring", "pass-1"),
            inputs=(("bits", "u64[]"), ("idx", "u32")),
            outputs=(("rank", "u32"),),
            unit="row",
            traversal=TraversalSpec("rows", "random", "row", True, ("bits",), ("rank",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("paper (Vigna 2008)", "WEA 2008 pp. 154-168 (clean-room; cf. GPL-3.0 sdsl-lite)", "clean-room from paper", "2008"),
            dead_end_note="row 114: POPCNT mandatory; table rank lost 11.5%",
            lean_spec="LeanBwt.Primitives.rank512",
            rust_fn="succinct_rank512_query",
            reads_per_unit=2, writes_per_unit=0, branches_per_unit=0.0,
            reference_impl=ref_rank512,
        ),
        PrimitiveSpec(
            id="succinct_select64_pdep_tzcnt",
            name="In-word select64(word, k) via BMI2 pdep + tzcnt",
            stages=("induction", "wiring", "mtf-and-runs"),
            inputs=(("word", "u64"), ("k", "u32")),
            outputs=(("pos", "u32"),),
            unit="word64",
            traversal=TraversalSpec("none", "none", "word64", False, ("word",), ("pos",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("paper (Pandey et al. 2017)", "SIGMOD 2017 pdep+tzcnt (clean-room; cf. GPL-3.0 sdsl-lite)", "clean-room from paper", "2017"),
            dead_end_note="row 3: runtime BMI2 check, never CPU model gating",
            lean_spec="LeanBwt.Primitives.select64",
            rust_fn="succinct_select64_bmi2",
            reads_per_unit=0, writes_per_unit=0, branches_per_unit=0.0,
            reference_impl=ref_select64,
        ),
        PrimitiveSpec(
            id="avx2_pdep_pext_scatter_extract",
            name="BMI2 64-bit pdep/pext bit-mask scatter & extract",
            stages=("mtf-and-runs", "pass-1", "induction", "wiring"),
            inputs=(("src", "u64"), ("mask", "u64")),
            outputs=(("dst", "u64"),),
            unit="word64",
            traversal=TraversalSpec("none", "none", "word64", False, ("src", "mask"), ("dst",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("Intel BMI2 ISA", "PDEP / PEXT 64-bit primitives", "clean-room idiom", "2013"),
            lean_spec="LeanBwt.Primitives.pdepPext",
            rust_fn="bmi2_pdep_pext_batch",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_pdep64,
        ),
        PrimitiveSpec(
            id="succinct_wavelet_matrix_step",
            name="Wavelet matrix single-level bitvector LF step",
            stages=("induction", "fallback-bwt"),
            inputs=(("bits", "u64[]"), ("pos", "u32")),
            outputs=(("bit", "u8"), ("next_pos", "u32")),
            unit="row",
            traversal=TraversalSpec("rows", "random", "row", True, ("bits",), ("next_pos",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("paper (Claude & Navarro 2012)", "SPIRE 2012 Wavelet Matrix (clean-room; cf. GPL-3.0 sdsl-lite)", "clean-room from paper", "2012"),
            lean_spec="LeanBwt.Primitives.waveletStep",
            rust_fn="succinct_wavelet_step",
            reads_per_unit=2, writes_per_unit=0, branches_per_unit=0.0,
            reference_impl=ref_wavelet_matrix_step,
        ),
        PrimitiveSpec(
            id="dp_kway_multisplit_l1buf",
            name="L1d micro-buffered 16/256-way radix multisplit",
            stages=("pass-1", "wiring", "fallback-bwt"),
            inputs=(("keys", "u8[]"), ("vals", "u32[]")),
            outputs=(("offsets", "u32[256]"), ("out", "u32[]")),
            unit="mtf_run",
            traversal=TraversalSpec("runs", "random", "run", True, ("keys", "vals"), ("out",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("Ashkiani et al. 2016 / Satish et al. 2010", "PPoPP 2016 Multisplit (CPU-adapted); SIGMOD 2010", "public literature", "2016"),
            lean_spec="LeanBwt.Primitives.multisplit",
            rust_fn="dp_multisplit_l1buf_256",
            reads_per_unit=2, writes_per_unit=2, branches_per_unit=0.02,
            reference_impl=ref_kway_multisplit,
        ),
        PrimitiveSpec(
            id="dp_merge_path_sorted",
            name="Merge-path diagonal binary-search sorted merge",
            stages=("induction", "wiring"),
            inputs=(("a", "u32[]"), ("b", "u32[]")),
            outputs=(("merged", "u32[]"),),
            unit="row",
            traversal=TraversalSpec("rows", "forward", "row", True, ("a", "b"), ("merged",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("Green, McColl & Bader 2012", "ICS 2012 Merge Path (CPU-adapted)", "public literature", "2012"),
            lean_spec="LeanBwt.Primitives.mergeSorted",
            rust_fn="dp_merge_path_u32",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.5,
            reference_impl=ref_merge_sorted,
        ),
        # --- Wiring / Chase / Fallback BWT ---
        PrimitiveSpec(
            id="libsais_bigram_histogram",
            name="Bigram histogram (per-first-symbol L-slice count)",
            stages=("fallback-bwt", "pass-1", "wiring"),
            inputs=(("ll", "u8[]"), ("bucket1", "u32[256]")),
            outputs=(("bucket2", "u32[65536]"),),
            unit="byte",
            traversal=TraversalSpec("bytes", "forward", "byte", True, ("ll",), ("bucket2",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libsais", "src/libsais.c (libsais_unbwt_compute_bigram_histogram)", "Apache-2.0 WITH LLVM-exception", "9dfb3270"),
            lean_spec="LeanBwt.Primitives.bigramHist",
            rust_fn="libsais_bigram_histogram",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_bigram_histogram,
        ),
        PrimitiveSpec(
            id="libsais_transpose_bucket2",
            name="Cache-blocked 256x256 u32 bucket matrix transpose",
            stages=("fallback-bwt", "wiring"),
            inputs=(("bucket2", "u32[65536]"),),
            outputs=(("bucket2_t", "u32[65536]"),),
            unit="block",
            traversal=TraversalSpec("none", "none", "block", True, ("bucket2",), ("bucket2_t",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libsais", "src/libsais.c (libsais_unbwt_transpose_bucket2)", "Apache-2.0 WITH LLVM-exception", "9dfb3270"),
            lean_spec="LeanBwt.Primitives.transpose256",
            rust_fn="libsais_transpose_bucket2",
            reads_per_unit=65536, writes_per_unit=65536, branches_per_unit=0.0,
            reference_impl=ref_transpose_256,
        ),
        PrimitiveSpec(
            id="libsais_first_symbols_coarse",
            name="Coarse first_symbols LUT (row>>5) + symbol_ends lookup",
            stages=("fallback-bwt", "wiring", "chase"),
            inputs=(("bucket1", "u32[256]"), ("rows", "u32[]")),
            outputs=(("syms", "u8[]"),),
            unit="row",
            traversal=TraversalSpec("rows", "random", "row", True, ("bucket1", "rows"), ("syms",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libsais", "src/libsais.c (libsais_unbwt_calculate_first_symbols)", "Apache-2.0 WITH LLVM-exception", "9dfb3270"),
            lean_spec="LeanBwt.Primitives.lookupFirstSymbol",
            rust_fn="libsais_first_symbols_lookup",
            reads_per_unit=2, writes_per_unit=1, branches_per_unit=0.03,
            reference_impl=ref_lookup_first_symbol,
        ),
        PrimitiveSpec(
            id="libsais_bipsi_symbol_rows",
            name="Bigram LF^2 packed scatter ((psi2<<8)|mid_sym)",
            stages=("fallback-bwt",),
            inputs=(("ll", "u8[]"), ("bucket2", "u32[65536]")),
            outputs=(("p_table", "u32[]"),),
            unit="byte",
            traversal=TraversalSpec("bytes", "random", "byte", True, ("ll", "bucket2"), ("p_table",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libsais", "src/libsais.c (calculate_biPSI_marks_symbol_rows)", "Apache-2.0 WITH LLVM-exception", "9dfb3270"),
            dead_end_note="row 29 & pair-walk: 65536 streams expensive on build",
            lean_spec="LeanBwt.Primitives.bipsiStep",
            rust_fn="libsais_bipsi_scatter",
            reads_per_unit=2, writes_per_unit=2, branches_per_unit=0.0,
            reference_impl=ref_bipsi_symbol_rows,
        ),
        PrimitiveSpec(
            id="libsais_run_lanes_scatter",
            name="AVX2 vectorized 16-row uniform-run scatter",
            stages=("fallback-bwt", "wiring"),
            inputs=(("ll", "u8[]"), ("counts", "u32[256]")),
            outputs=(("tt", "u32[]"),),
            unit="byte",
            traversal=TraversalSpec("bytes", "forward", "byte", True, ("ll",), ("tt",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libsais", "src/libsais.c (RUN_LANES); cf. 2026-11-05-build-run-vectors.md", "Apache-2.0 WITH LLVM-exception", "9dfb3270"),
            lean_spec="LeanBwt.Primitives.runLanesScatter",
            rust_fn="libsais_run_lanes_scatter_avx2",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.06,
        ),
        PrimitiveSpec(
            id="libsais_fib_chain_marks",
            name="Fibonacci-hashed per-window chain mark placement",
            stages=("fallback-bwt", "chase"),
            inputs=(("n", "u32"), ("end", "u32")),
            outputs=(("marks", "u32[]"),),
            unit="block",
            traversal=TraversalSpec("none", "none", "block", True, (), ("marks",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libsais", "src/libsais.c (libsais_unbwt_mark_row)", "Apache-2.0 WITH LLVM-exception", "9dfb3270"),
            lean_spec="LeanBwt.Primitives.fibMarkRow",
            rust_fn="libsais_fib_marks",
            reads_per_unit=0, writes_per_unit=3516, branches_per_unit=0.0,
        ),
        PrimitiveSpec(
            id="avx2_gather_step_k4",
            name="4-lane software-prefetched dependent chase step",
            stages=("chase", "fallback-bwt"),
            inputs=(("edges", "u32[]"), ("starts", "u32[4]")),
            outputs=(("codes", "u32[]"),),
            unit="row",
            traversal=TraversalSpec("rows", "random", "row", True, ("edges",), ("codes",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("Ainsworth & Jones 2017", "CGO 2017 Software Prefetching for Indirect Accesses", "public literature", "2017"),
            lean_spec="LeanBwt.Primitives.chaseStep",
            rust_fn="chase_prefetched_k4",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
        ),
        PrimitiveSpec(
            id="avx2_gather_step_k8_vpgather",
            name="8-lane AVX2 vpgatherdd dependent chase step",
            stages=("chase", "fallback-bwt"),
            inputs=(("edges", "u32[]"), ("starts", "u32[8]")),
            outputs=(("codes", "u32[]"),),
            unit="row",
            traversal=TraversalSpec("rows", "random", "row", True, ("edges",), ("codes",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("Intel AVX2 ISA", "vpgatherdd 8-lane gather (dead-end rows 44,126)", "clean-room idiom", "2013"),
            dead_end_note="rows 44,126: slower than scalar K=4 on GDS-mitigated CPUs",
            lean_spec="LeanBwt.Primitives.chaseStep",
            rust_fn="chase_vpgatherdd_k8",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
        ),
        PrimitiveSpec(
            id="dp_pointer_jump_doubling",
            name="Pointer-jumping doubling step (next[i] = next[next[i]])",
            stages=("chase", "fallback-bwt"),
            inputs=(("next", "u32[]"),),
            outputs=(("next2", "u32[]"),),
            unit="row",
            traversal=TraversalSpec("rows", "random", "row", True, ("next",), ("next2",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("Wyllie 1979 / JáJá 1992", "Introduction to Parallel Algorithms (list ranking)", "public literature", "1992"),
            dead_end_note="row 26: 4.9-5.8 ns/row; priced to quantify bulk-chase limit",
            lean_spec="LeanBwt.Primitives.pointerJump",
            rust_fn="dp_pointer_jump_step",
            reads_per_unit=2, writes_per_unit=1, branches_per_unit=0.0,
            reference_impl=ref_pointer_jump,
        ),
        # --- Spelling & Settle ---
        PrimitiveSpec(
            id="zstd_wildcopy_16_32",
            name="Branchless overlapping 16B/32B wildcopy phrase emit",
            stages=("spelling", "settle"),
            inputs=(("src", "u8[]"), ("lens", "u16[]")),
            outputs=(("dst", "u8[]"),),
            unit="row",
            traversal=TraversalSpec("words", "forward", "row", False, ("src", "lens"), ("dst",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("zstd", "lib/common/zstd_internal.h (ZSTD_wildcopy)", "BSD-3-Clause", "6b69fd7c"),
            dead_end_note="row 138: check vs __memcpy_avx_unaligned_erms on 99.8 B mean LONG",
            lean_spec="LeanBwt.Primitives.wildcopySpec",
            rust_fn="zstd_wildcopy_32",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
        ),
        PrimitiveSpec(
            id="libdeflate_pshufb_repeat_copy",
            name="SSSE3 pshufb periodic-offset repeat fill (offset 1..15)",
            stages=("spelling", "settle"),
            inputs=(("src", "u8[]"), ("offset", "u32"), ("len", "u32")),
            outputs=(("dst", "u8[]"),),
            unit="byte",
            traversal=TraversalSpec("bytes", "forward", "byte", False, ("src",), ("dst",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("libdeflate", "lib/x86/decompress_impl.h (repeat_table + copy_match_ssse3)", "MIT", "01c8a30f"),
            lean_spec="LeanBwt.Primitives.periodicFill",
            rust_fn="libdeflate_pshufb_repeat_fill",
            reads_per_unit=1, writes_per_unit=1, branches_per_unit=0.0,
        ),
        PrimitiveSpec(
            id="avx2_rle1_quartet_scan",
            name="AVX2 2-load equal-quartet RLE1 scanner (128B unrolled)",
            stages=("settle",),
            inputs=(("bytes", "u8[]"),),
            outputs=(("quartet_pos", "u32[]"),),
            unit="byte",
            traversal=TraversalSpec("bytes", "forward", "byte", False, ("bytes",), ("quartet_pos",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("AVX2 idiom / repo", "128B-unrolled 2-load m1 equal-4B detector (row 50)", "clean-room idiom", "2026"),
            dead_end_note="row 50: 1-load alignr Port-5 bound; 2-load m1 optimal",
            lean_spec="LeanBwt.Primitives.rle1QuartetMask",
            rust_fn="avx2_rle1_quartet_scan",
            reads_per_unit=1, writes_per_unit=0, branches_per_unit=0.001,
            reference_impl=ref_rle1_quartet_mask,
        ),
        PrimitiveSpec(
            id="avx2_pclmul_crc32_barrett",
            name="128-bit PCLMULQDQ fold + zero-table Barrett CRC-32/BZIP2",
            stages=("settle",),
            inputs=(("bytes", "u8[]"), ("seed", "u32")),
            outputs=(("crc", "u32"),),
            unit="byte",
            traversal=TraversalSpec("bytes", "forward", "byte", False, ("bytes",), ("crc",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("Intel CLMUL 2009", "Gopal et al., Fast CRC with PCLMULQDQ", "public literature", "2009"),
            dead_end_note="rows 47,60,148: 128-bit PCLMULQDQ runs on Comet Lake i9",
            lean_spec="LeanBwt.Primitives.crc32Bzip2",
            rust_fn="pclmul_crc32_barrett",
            reads_per_unit=1, writes_per_unit=0, branches_per_unit=0.0,
        ),
        PrimitiveSpec(
            id="avx2_vpsadbw_byte_hist_reduce",
            name="AVX2 predicate match count (vpcmpeqb + vpmovmskb + popcnt)",
            stages=("pass-1", "mtf-and-runs", "settle"),
            inputs=(("bytes", "u8[]"), ("target", "u8")),
            outputs=(("count", "u32"),),
            unit="byte",
            traversal=TraversalSpec("bytes", "forward", "byte", False, ("bytes",), ("count",)),
            fusion_in=CLOSED_ONLY,
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("AVX2 idiom", "vpcmpeqb + vpmovmskb + popcnt", "clean-room idiom", "2026"),
            lean_spec="LeanBwt.Primitives.countEq",
            rust_fn="avx2_count_eq_u8",
            reads_per_unit=1, writes_per_unit=0, branches_per_unit=0.0,
        ),
    ]


if __name__ == "__main__":
    cat = build_catalogue()
    print(f"Catalogue size: {len(cat)} atomic primitives (0 hand-fused)")
    by_stage: dict[str, int] = {}
    for p in cat:
        for s in p.stages:
            by_stage[s] = by_stage.get(s, 0) + 1
    for s, cnt in sorted(by_stage.items()):
        print(f"  {s:16s}: {cnt}")
