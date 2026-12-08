# Explore: the raw-AVX2 RLE1 unrle against libbzip2 on valid RLE1-dense streams

30 November 2026. Claim `explore`. Master 77878d82, whose decoder inputs (`src/`, `Cargo.*`, `build.rs`) are identical to the v0.5.22 candidate 91b7d73f (#1703), so this tests exactly the kernel the release ships.

**Question.** v0.5.22 makes `unrle_avx2_2load` (62-byte strides, two adjacent-byte compares, inline AVX2 run fills) the default AVX2 RLE1 kernel. Its exactness evidence was unit tests, Miri on `rle::tests::miri_*` and green CI. Mutation fuzzing against libbzip2 mostly produces *invalid* streams (2,479 of 602,256 classic cases decode at all), so it barely exercises a kernel that runs only after a block's CRC-relevant stages succeed. I tried to falsify the release's premise on valid streams.

**Decision rule, written before data.** Any byte mismatch or nonzero exit on a stream libbzip2 wrote is a FAIL. Otherwise PASS, for the shapes whose route coverage is measured (not inferred).

## Method

- `rle_diff.py`: random originals of four shapes, compressed by libbzip2 1.0.8 (Python `bz2`, level 1..9), decoded by `examples/bzcat` at 1, 2 and 4 threads with AVX2 kernels and at 4 threads with the scalar kernels (`BUNZIP_SIMD=off`), output compared byte for byte.
  - `runs`: runs of 4..600 equal bytes (with extra weight on 4, 5, 8, 9, 255, 256, 259, 260, 263, 510, 511: the 255 split and counts near it) after literal gaps of every length 0..70, so a run starts at every phase of the 62-byte stride. Alphabets 2..256.
  - `selfcount`: a run of length 4 + c of byte c, so the count byte equals the run's byte (it must not start a further run), then 0..2 bytes.
  - `edge`: alternating stretches of 1..4 equal bytes (exactly 3 and exactly 4: count 0).
  - `mixed`: random literal stretches of 0..199 bytes then a run of 4..299.
  - Sizes 1 B .. 2.5 MB, so single short blocks, the < 96-byte scalar-only tail, and multi-block streams.
- `cov.py` with `coverage-instrument.patch` (a throwaway worktree, never committed to `src/`): counters on `unrle_avx2_2load`, `unrle_scalar` and `unrle_in_place`, printed by `bzcat` under `RLE_COV`.
- Also the existing differential fuzzer, `examples/fuzz`, 300 s each: `classic` (seed 20261130) and `read-api` (seed 3011261), 4-vCPU VM with AVX2/BMI2/AVX-512F.

## Results

| run | decodes | original bytes | fail |
|---|---|---|---|
| `rle_diff.py` seed 11, 700 files x 4 configs | 2,800 | 368,250,572 | 0 |
| seed 12 | 2,800 | 387,053,066 | 0 |
| seed 13 | 2,800 | 361,179,781 | 0 |
| `fuzz classic` 300 s | 602,256 cases | | 0 |
| `fuzz read-api` 300 s | 13,389 cases | | 0 |

The only disagreements the fuzzer counts are the documented ones: libbzip2 decodes a randomised block this decoder refuses (43 classic, 1 read-api).

**Route coverage (seed 7, 160 files, 1 and 4 threads give identical counts):**

| shape | files | `unrle_avx2_2load` calls | bytes through it | `unrle_in_place` calls |
|---|---|---|---|---|
| mixed | 39 | 51 | 8,717,528 | 0 |
| runs | 32 | 37 | 2,966,539 | 28 |
| selfcount | 50 | 50 | 1,494,206 | 50 (staged hand-off into `unrle`) |
| edge | 39 | 0 | 0 | 104 |

Every `unrle_avx2_2load` call is matched by one `unrle_scalar` call, its sub-96-byte tail. `edge` reaches only the in-place route (`find_runs_avx2`, unchanged by #1703 apart from deleting an unused arm), so it tests that route, not the new kernel.

## Reading

**PASS: the premise holds.** 8,400 valid decodes of 1.12 GB of RLE1-dense originals, three of the four shapes reaching the new kernel on the column route and through the in-place route's stage hand-off, gave the original bytes every time, at every thread count and on both kernel sets. A code read agrees: a run is taken at the first set bit of `tri` from `cur`, bits below `tz + 5` are cleared so a count byte never starts a run, a run crossing the stride end moves `next_i` past it, and `room!`'s scalar exit happens only at a clean position.

**What this does not show.** It does not distinguish `room!`'s two branches (grow, or finish in the scalar loop) from the ordinary tail: Miri's `miri_*` tests cover those. It is not a performance result. Inputs come from one encoder (libbzip2); a stream from another encoder that libbzip2 also decodes has the same RLE1 grammar, so this is not expected to matter.
