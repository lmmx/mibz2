# Investigation log: explore--knuth-decoder-operability (append-only)

Lease: `hold/explore--knuth-decoder-operability`, session e73bfe9d0b65, acquired 2026-12-04 16:09Z.
Inputs: mibz2 master `1f1083a072e01fb0acadbf7d3b203788c9e55ca4`; read-only inventory
`spin-arb/knuth-fascicles` at `ad101d6546339a97a14dd160574455c075c5b760` (never written).

## 2026-12-04 16:20Z — E1 frozen before data: Knuth's MXOR CRC mapped to x86

Question: does the CRC-32/BZIP2 generalisation of Knuth's octabyte MXOR CRC (inventory
`cyclic-redundancy-check`, `mor-mxor-instructions`; pf1a p.51 eqs. (182)-(183)) beat the shipped
`mibz2::crc::crc32` (4-lane 128-bit PCLMULQDQ fold, `src/crc.rs`) as a CRC kernel?

- Variants: `mxor_pshufb` (each 8x8 matrix as two VPSHUFB nibble lookups: AVX2 only, the
  instruction set of the pinned i9-10900K, which has PCLMULQDQ/BMI2/MOVBE but no GFNI,
  `docs/journal/2026-11-06-team-size/lscpu.txt`) and `mxor_gfni` (GF2P8AFFINEQB). Both 16
  gathered stripes, combined by x^(8L) mod P, the shipped kernel finishing the tail.
- Exactness first: every length 0..=4096 plus 64 KiB, 64 KiB+1, 900,000 and 900,007 bytes at two
  alignments, both variants equal to `crc::crc32` (else the arm is void).
- Rule: an arm counts as a candidate only if its median throughput is >= 1.10x `shipped` at both
  65,536 and 900,000 bytes (warm, 64 MiB of CRC per sample, 11 interleaved rounds) on this host.
  The i9 verdict is `mxor_pshufb` on this host plus a port count (no i9 run; no spend).
- Host: 4-vCPU KVM "Intel Xeon Processor @ 2.10GHz" with AVX-512F, GFNI and VPCLMULQDQ; one
  unpinned process. This host is not the i9; its ratios are scoped to it.
- Budget: this one comparison, about 1 hour including the code. No production change.

## 2026-12-04 16:40Z — E1 result: STOP (both arms exact, both far below the rule)

Derivation and exact reference: `mxor_crc32.py` (run `python3 -I mxor_crc32.py 2000`): Knuth's
identity alpha x^64 = (alpha A) + (alpha B) x^-8 (mod p) needs four matrices for a degree-32
polynomial, alpha x^64 = sum_j (alpha A_j) x^(-8j) (mod P), j = 0..3, A_j the bytes of
alpha x^88 mod P; 2,007 random/edge inputs equal bitwise CRC-32/BZIP2 (check value 0xFC891918)
and 6/6 equal libbzip2's stored block CRCs. Matrices (row i = image of bit i): A0 `5b b7 6a d4 ad
5f be 79`, A1 `a1 43 46 8c d8 70 e0 00`, A2 `dc b9 6e dd a7 52 a4 55`, A3 `ca 94 9f 3e cb 21 42 33`.
Four MXORs per octabyte against Knuth's two for CRC-16.

The first timing (`e1-raw.txt`, binary f6350618) is VOID as a comparison: `update` lacked
`#[target_feature]`, so every intrinsic was an out-of-line call (0.22-0.24 GB/s). Repaired by
separate `avx2` and `avx2,gfni` entry points around one inlined body; objdump shows no calls in
either hot loop (only the per-stripe `mulmod` combine and the shipped tail), and the AVX2-only
entry contains no GFNI instruction. Repaired binary d2a07415, `e1-raw-2.txt`:

| bytes | shipped `crc::crc32` | `mxor_pshufb` (AVX2 only, i9 set) | `mxor_gfni` |
|---:|---:|---:|---:|
| 65,536 | 18.53 GB/s [17.42, 22.29] | 3.86 [2.88, 4.96] = **0.21x** | 6.00 [4.92, 6.15] = **0.32x** |
| 900,000 | 21.11 GB/s [18.68, 22.31] | 7.13 [5.57, 7.39] = **0.34x** | 10.01 [9.06, 10.57] = **0.47x** |

Medians [min, max] of 11 interleaved rounds, 64 MiB each, pinned to CPU 1; exactness 8,202/8,202
buffers for both arms first. Rule (>= 1.10x at both sizes): **both arms fail; STOP.**

Why, in units rather than seconds: the MXOR form does remove the byte reversal that the
MSB-first CRC forces on the carry-less fold (the matrices act on whole bytes, and the byte order
becomes the direction of a 64-bit shift), but it pays for that with information density. One
PCLMULQDQ consumes 64 data bits against a 32-bit constant; one 8x8 matrix product consumes 8 bits
per byte lane, and a degree-32 polynomial needs four of them per byte. Per 32 data bytes the GFNI
arm issues 4 affine + 6 shifts + 7 XORs + a gather (~22 vector uops) against ~12 for the shipped
fold (2 loads, 2 PSHUFB, 4 PCLMULQDQ, 4 XORs per 32 bytes); the measured 0.47x is roughly that ratio. On
the i9 each affine becomes two PSHUFB on port 5 (8 per 32 bytes, 16 per 64 bytes, against the
shipped 12 and the dissection's best 10 port-5 uops per 64 bytes), so the i9 arm is dominated a
priori and measures 0.34x here. More stripes would raise ILP, not lower the uop count; the
obstruction is the 8-bit granularity of the matrix product, not scheduling.
Scope: this 2.1 GHz KVM Xeon with GFNI/VPCLMULQDQ, warm, one thread; no i9 run.

## 2026-12-04 16:55Z — housekeeping

`rustfmt` was applied to `mxor-bench/src/main.rs` after the E1 measurement (layout only; the
measured binary d2a07415 was built from the commit ba6257a6 source). Report and findings frozen.
