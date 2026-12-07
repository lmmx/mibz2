#!/usr/bin/env python3
"""Station census of the knuth-fascicles inventory against the bzip2 decoder.

    python3 -I census.py KNUTH_CHECKOUT > census.tsv

KNUTH_CHECKOUT is a read-only checkout of spin-arb/knuth-fascicles (pinned for this record
at ad101d6546339a97a14dd160574455c075c5b760). Every concept record gets one row: its
section, the decoder station it bears on (or `-`), a status and the evidence. Concepts named
in OVERRIDES were inspected one by one against mibz2 at origin/master 1f1083a0. Every other
concept takes its section's default, whose reason is stated in SECTION_DEFAULTS. Statuses:

- embodied-hw: the construction is a single instruction on the pinned target (i9-10900K,
  Comet Lake: BMI1/2, POPCNT, LZCNT, PCLMULQDQ, AVX2; no GFNI, no AVX-512)
- embodied-code: mibz2 already uses the construction in source (file cited)
- tested-dominated: measured in this investigation and dominated (README Entry 2)
- dominated: inapplicable on the target, or beaten by an embodied method; reason given
- no-consumer: no decoder station performs the problem the construction solves
"""

import glob
import os
import re
import sys
import tomllib

SECTION_DEFAULTS = {
    "7.1.1": (
        "-",
        "no-consumer",
        "Boolean basics; the decoder evaluates no Boolean function family",
    ),
    "7.1.2": (
        "-",
        "no-consumer",
        "Boolean evaluation chains; no decoder function is synthesised from a truth table",
    ),
    "7.1.3": (
        "-",
        "no-consumer",
        "bitwise trick with no bzip2 decode consumer (graphics, games, lower-bound theory)",
    ),
    "7.1.4": (
        "-",
        "no-consumer",
        "BDD/ZDD representation of Boolean functions and families; the decoder represents no such family",
    ),
    "7.2.1": (
        "-",
        "no-consumer",
        "exhaustive generation of combinatorial objects; decoding generates nothing, it follows one given permutation",
    ),
    "7.2.2": (
        "-",
        "no-consumer",
        "backtrack search / SAT / exact cover; decoding has no search: every step is determined by the input",
    ),
    "7.4.1": (
        "-",
        "no-consumer",
        "graph traversal/components; the LF permutation is one cycle per block and its cycle walk is the decode itself",
    ),
    "7.5.1": ("-", "no-consumer", "bipartite matching; no assignment problem in decoding"),
}

# id: (station, status, evidence)
OVERRIDES = {
    "sideways-addition": (
        "S;C",
        "embodied-hw",
        "POPCNT (count_ones: src/bwt.rs:672 run-join table, src/runs/fold.rs); as a canonical-length rank it is tested-dominated (README Entry 2: 1.97x the 10-bit LUT)",
    ),
    "ruler-function": (
        "S;M;R",
        "embodied-hw",
        "TZCNT (trailing_zeros: src/runs.rs:628,767,832; src/bwt.rs:589; src/block.rs)",
    ),
    "binary-logarithm-function": (
        "C;E",
        "embodied-hw",
        "LZCNT (leading_zeros: src/open.rs, src/open/outq.rs, src/block.rs)",
    ),
    "fredman-willard-msb": (
        "-",
        "dominated",
        "constant-step lambda by multiplication; LZCNT is one instruction on the target",
    ),
    "algorithm-7-1-3b": (
        "-",
        "dominated",
        "Brodal's lambda; LZCNT is one instruction on the target",
    ),
    "rightmost-bit-operations": (
        "C;E;M",
        "embodied-code",
        "x & (x - 1) and relatives: src/open/endpoint.rs, src/open/outq.rs, src/cells_w12.rs, src/block.rs",
    ),
    "zero-byte-test": (
        "D",
        "embodied-code",
        "Mycroft eq. (90) in src/python.rs:38-57 (find_newline: x = w ^ 0x0a..0a; (x - l) & ~x & h), read from the rightmost flag (trailing_zeros), the direction eq. (90) makes exact (exercise 94: only the rightmost zero is determined); RLE1 run finding uses AVX2 byte compares instead (src/rle.rs, src/runs.rs)",
    ),
    "swar": (
        "M;R;D",
        "embodied-code",
        "AVX2 is the SIMD-width form: _mm256_cmpeq_epi8 + movemask in src/mtf.rs, src/runs.rs, src/rle.rs; 64-bit SWAR in src/python.rs",
    ),
    "packing-and-unpacking": (
        "C;E",
        "embodied-code",
        "short words packed 15 bytes + length byte in u128 (src/open/endpoint.rs short_payload/join); 32-bit LUT entries with three 8-bit symbols and a 6-bit shift (src/huff.rs:19-36)",
    ),
    "bit-reversal": (
        "S",
        "embodied-code",
        "u16::reverse_bits of the 16-bit used-map in block headers (src/block.rs:469), header-only cost",
    ),
    "endianness": (
        "S",
        "embodied-code",
        "bzip2 bits are MSB-first: big-endian word loads (src/bits.rs)",
    ),
    "bit-extraction-by-delta-shifts": (
        "S;M",
        "dominated",
        "compress = BMI2 PEXT, one instruction on Comet Lake; mibz2 has no live PEXT/PDEP (0 uses in src/); the RLE2 bitmap probes that would use it are recorded in research/composition-probes/rle2-bitmap-huff-scanner",
    ),
    "sheep-and-goats-operation": (
        "-",
        "dominated",
        "PEXT twice (sheep and goats); no decoder consumer of a full bit partition",
    ),
    "delta-swap": (
        "S",
        "embodied-code",
        "the compiler's lowering of reverse_bits (src/block.rs:469) on x86-64 is delta-swaps; header-only",
    ),
    "bit-permutation-by-delta-swaps": (
        "-",
        "no-consumer",
        "no arbitrary bit permutation in decoding",
    ),
    "perfect-shuffle": (
        "E",
        "no-consumer",
        "lanes emit contiguous segments (src/open/lanes.rs), never interleaved bytes; no zip is needed",
    ),
    "cyclic-redundancy-check": (
        "R",
        "dominated",
        "eq. (183) does 8 bytes by two 8x8 GF(2) products (MXOR); x86 has MXOR only as GFNI GF2P8AFFINEQB, absent on Comet Lake; mibz2 computes the block CRC by slicing-by-16 or PCLMULQDQ folding (src/crc.rs:2, 126), which processes 16+ bytes per carry-less multiply",
    ),
    "mor-mxor-instructions": (
        "R",
        "dominated",
        "no GFNI on the pinned i9-10900K (Comet Lake); emulation is a table walk slower than PCLMULQDQ",
    ),
    "nim-sum": ("R", "embodied-hw", "XOR (CRC combination, XOR-linked rows in src/open.rs)"),
    "nim-multiplication": (
        "-",
        "no-consumer",
        "Conway's field GF(2^2^k); CRC arithmetic is GF(2)[x] mod a degree-32 polynomial, done by PCLMULQDQ",
    ),
    "two-adic-integers": ("-", "no-consumer", "theory of the domain; no operation"),
    "magic-masks": (
        "D",
        "embodied-code",
        "the 0x0101..01 / 0x8080..80 masks of the zero-byte test (src/python.rs)",
    ),
    "branchless-computation": (
        "S;M;E",
        "embodied-code",
        "the scanner's LUT entry carries its own shift (e & 63, src/huff.rs:27); conditional moves throughout; mispredicts are profiled in frontier/surface.tsv (M: 17.47% 2-bit misses)",
    ),
    "pattern-01r-detection": (
        "S",
        "no-consumer",
        "marks 0 1^r runs; the block magic 0x314159265359 is not of that form, and the 48-bit search at all bit offsets is not posed in the inventory",
    ),
    "range-minimum-query": ("-", "no-consumer", "no LCP/RMQ consumer in decoding"),
    "nearest-common-ancestor-problem": ("-", "no-consumer", "no tree queries in decoding"),
    "algorithm-7-1-3v": ("-", "no-consumer", "Schieber-Vishkin NCA; no tree queries"),
    "sideways-heap": ("-", "no-consumer", "supports NCA/RMQ; no consumer"),
    "navigation-pile": (
        "-",
        "no-consumer",
        "priority queue in a sideways heap; decoding needs none",
    ),
    "scattered-accumulator": (
        "-",
        "no-consumer",
        "masked-field counting; RUNA/RUNB values are bijective base-2 digits, decoded by the scanner's coalesced runs (src/huff.rs)",
    ),
    "submask-enumeration": ("-", "no-consumer", "enumeration"),
    "gospers-hack": ("-", "no-consumer", "enumeration of k-subsets"),
    "negafibonacci-number-system": (
        "M",
        "no-consumer",
        "the inventory's only non-standard numeration besides the combinatorial number system; RUNA/RUNB is bijective base 2, which the inventory does not record",
    ),
    "combinatorial-number-system": (
        "M",
        "no-consumer",
        "ranks combinations; not RUNA/RUNB's bijective base 2",
    ),
    "dancing-links": (
        "C",
        "no-consumer",
        "the Open elimination deletes nodes from doubly linked lists (src/open/endpoint.rs Links: prev/next per side) but never restores them, so DLX's undo, its point, is unused",
    ),
    "dancing-cells": (
        "C",
        "dominated",
        "sparse-set cells give O(1) delete/undo without pointers but no order; the elimination needs each side's order (prev/next), so it cannot use them",
    ),
    "sparse-set": ("C", "dominated", "unordered; see dancing-cells"),
    "union-find": (
        "C",
        "no-consumer",
        "7.4.1.1 is barely started in pf12a; the construction merges by list elimination, not by set union",
    ),
    "prime-string": (
        "C",
        "no-consumer",
        "Lyndon words and Algorithm F build de Bruijn cycles; the bridge to the BWT (the standard permutation and the Gessel-Reutenauer / Crochemore-Desarmenien-Perrin correspondence) is absent, so nothing reaches LF cycles",
    ),
    "algorithm-7-2-1-1f": ("C", "no-consumer", "prime-string generation; see prime-string"),
    "de-bruijn-cycle": ("C", "no-consumer", "see prime-string"),
    "universal-cycle-of-permutations": ("-", "no-consumer", "generation"),
    "transfer-matrix-method": (
        "S",
        "no-consumer",
        "could count symbols per B-bit window analytically, but the lookup census is already exact by enumeration (examples/huff_lookup_census.rs; rle2-bitmap-huff-scanner's information-theoretic ceiling)",
    ),
    "basic-ram": (
        "S",
        "tested-dominated",
        "the model itself ranks the precomputed table first (one load step against about seven ops); README Entry 2 measures the same order",
    ),
    "broadword-chain": ("S", "tested-dominated", "README Entry 2"),
    "broadword-computing": (
        "S",
        "tested-dominated",
        "parallelism inside a word amortises over fields; the scan consumes one field per loop-carried step (README Entry 2)",
    ),
    "memo-cache": (
        "C",
        "dominated",
        "hash-consing of joined words was tried: gen_cache.pairs hit 1.06% (frontier/surface.tsv C-A6b)",
    ),
    "unique-table": ("C", "dominated", "see memo-cache"),
}


def section(t):
    """The first 7.x section a concept is defined or occurs in, or empty."""
    for x in (t.get("defined_in") or []) + (t.get("occurs_in") or []):
        m = re.search(r":(7(?:\.\d+)+)", x)
        if m:
            return m.group(1)
    return ""


def main():
    """Write the census TSV for the inventory checkout named on the command line."""
    root = sys.argv[1]
    files = sorted(glob.glob(os.path.join(root, "inventory/concepts/*.toml")))
    print("concept\tsection\tlabel\tstation\tstatus\tevidence")
    seen = set()
    for f in files:
        with open(f, "rb") as fh:
            t = tomllib.load(fh)
        cid = t["id"]
        sec = section(t)
        if cid in OVERRIDES:
            st, status, ev = OVERRIDES[cid]
            seen.add(cid)
        else:
            key = ".".join(sec.split(".")[:3]) if sec else ""
            st, status, ev = SECTION_DEFAULTS.get(
                key, ("-", "no-consumer", "no section; inspected: no decoder consumer")
            )
            ev = "section default: " + ev
        label = t.get("label", "").replace("\t", " ")
        print(f"{cid}\t{sec}\t{label}\t{st}\t{status}\t{ev}")
    missing = sorted(set(OVERRIDES) - seen)
    if missing:
        sys.exit(f"override ids not in the inventory: {missing}")


if __name__ == "__main__":
    main()
