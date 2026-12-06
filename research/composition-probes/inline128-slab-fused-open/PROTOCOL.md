# Frozen Pre-Data Protocol: `decoder-composition--inline128-slab-fused-open`

- **Programme:** `decoder-composition`
- **Investigation:** `inline128-slab-fused-open`
- **Mechanisms:** `edges-overlaid-inline128-endpoint`, `zero-permute-gather-rle1-crc`, `speculative-l1d-slab-rle1-crc`
- **Base `origin/master` pin:** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Draws on (provenance):**
  - `research/composition-probes/wide-overlaid-pipelined-open/REPORT.md@6a73ae9697d801135c444e661de3f4f6cc1530ec` (`OverlaidAos6` + `Slot4` zero-heap reference)
  - `docs/notebook/2026-12-02-explore-machine-capacity/README.md@6a73ae9697d801135c444e661de3f4f6cc1530ec` (18.75 -> 10.3 Ir/B 10 GB/s work budget)
  - `research/composition-probes/rle1-boundary-summary/README.md@6a73ae9697d801135c444e661de3f4f6cc1530ec` (exact 5-state RLE1 chunk boundary semantics)
- **Safety contract:** `#![forbid(unsafe_code)]` throughout the standalone probe crate (calling only `mibz2`'s existing safe public API); zero edits to root `src/`, `Cargo.*`, `bench/`, or `frontier/atlas/catalog.json`.

## 1. Question

On the Open route (`~76%` of total worker instructions on Wikidata: `Open` construction `7.64 Ir/B`, 4-lane walk `3.68 Ir/B`, `MTF/RLE2` `2.07 Ir/B`, `RLE1+CRC` `0.93 Ir/B`, `memset/memcpy` `1.41 Ir/B`), can we compose three zero-extra-heap `#![forbid(unsafe_code)]` capabilities to remove both construction work and post-walk full-block memory passes simultaneously:

1. **M1 (`edges-overlaid-inline128-endpoint`):** Store every node's 16-byte `u128` inline-15 word **directly inside the node overlaid in `edges`** via Rust `slice::as_chunks_mut::<N>()` — testing both `I8` (`[u32; 8]` = 32 B/node, half-cache-line packed `u16` links) and `I9` (`[u32; 9]` = 36 B/node, unpacked `u32` links) — so ~94% of `Elim::join` steps complete in registers with **zero rule allocation, zero `rules[]` read/write, and zero arena bounds/grow check**, while `Dictionary::code` hashes inline words directly without `pairs` lookups and eliminates dead `Counts` updates, all at `0 B` extra heap beyond `edges`.
2. **M2 (`zero-permute-gather-rle1-crc`):** Eliminate `lanes::walk`'s Pass 2 (`900 KiB` in-place 4 KiB chunk cycle permutation) and Pass 3 (`900 KiB` backward `copy_within` tail insertion) by streaming unordered 4 KiB chunks and segment tails directly in cycle order through an **Exact Boundary Independence Lemma** (`L >= 4`, `!(s[L-4..L] all equal)`, and `s[L-1] != next_slice[0]`) dispatching ~99% of chunks straight to `mibz2::rle::unrle` (AVX2 2-load) + L1/L2-hot `mibz2::crc::update_with` (PCLMULQDQ), producing exact contiguous `Vec<u8>` + `u32` CRC32.
3. **M3 (`speculative-l1d-slab-rle1-crc`):** Run AVX2 RLE1 + PCLMULQDQ CRC32 **at 4 KiB L1d slab flush time** inside the 4-lane walk using `4096 + 64`-byte lane slabs (so the 1-byte lookahead `slab[4096]` is already L1d-hot for the Boundary Independence Lemma), combining `<= 16` segment CRCs via exact GF(2) `crc32_combine`, and repairing any straddling segment boundary (`< 1%` of boundaries, plus adversarial `onebyte` phase shifts) with **zero raw-byte buffer** by re-walking only the affected segment from its anchor in `edges` with exact carry state. Measure both zero-stitch vectored output (`V5_vec`) and contiguous stitch (`V5_contig`) honestly.
4. **M4 (Native Composition + Early-Bail MTF Diagnostic):** Compose `Slot4` (`OutQ16` direct-offset 1 KiB cursor) + winning `Inline128` (`I8` or `I9`) + M2 (`V4_contig`) and M3 (`V5_vec`), and measure `mtf-fold`'s exact `0.21` vs stale `0.28` literal-refusal fix + lazy buffer sizing on real text guard blocks.

## 2. Exactness & Adversarial Verification Contract (Rule 0)

All variants MUST pass with **0 failures**:
1. `#![forbid(unsafe_code)]`, `cargo clippy --release --all-targets -- -D warnings` clean.
2. Exhaustive differential verification of `I8`, `I9`, and `Aos6` against `mibz2::bwt::Plain`:
   - All `510` binary columns `n = 1..=8` across all marks `p in 0..n`.
   - All `363` ternary columns `n = 1..=5` across all marks `p in 0..n`.
   - `300` seeded large columns (`n` up to `200,000`) covering multi-cycle/periodic blocks (`cycle_bytes < n`), spirals (`width > CERTIFIED_WIDTH`), `LONG`-word cascades, and exact `SLAB`-boundary crossings.
3. Exhaustive & adversarial differential verification of `ZeroPermuteGatherRleCrc`, `SpeculativeL1dSlabRleCrc`, and GF(2) `crc32_combine` against `mibz2::rle::unrle` + `mibz2::crc::crc32`:
   - All 4-byte RLE1 straddle alignments (`AAAA|cnt`, `AAA|A,cnt`, `AA|AA,cnt`, `A|AAA,cnt`, `AAAA,cnt|AAAA,cnt`, `AAAA,A|AAA,cnt`) positioned across 4096-byte chunk boundaries AND across 16-anchor segment boundaries.
   - Constant-byte `onebyte` blocks (phase-rotating across all 16 segments), periodic blocks (`repeat(n)`), and `RunUnfinished` error parity.
   - Malformed-input `ErrorKind` parity (`BadOrigPtr`, `BlockCrc`, `RunUnfinished`, `Truncated`) against `mibz2::decode`.
4. Exact byte-for-byte and CRC-32 parity against `mibz2::decode` on every single block of all primary and guard corpora.

## 3. Corpora (Real `bzip2` Level-9 Streams)

Generated deterministically by `gen_corpora.py` (with SHA-256 recorded in `data/MANIFEST.sha256`):
- **Primary Open-regime corpora:**
  - `open_low_rn.bz2`: ~12 MiB structured Wikidata-like JSON/entity/markup stream (`r/n ≈ 0.08–0.10`, `m/n ≈ 0.08–0.12`).
  - `open_mid_rn.bz2`: ~12 MiB mixed structured entities + descriptions (`r/n ≈ 0.12–0.15`, `m/n ≈ 0.14–0.18`).
  - `open_dense_rn.bz2`: ~9 MiB dense Open-band corpus (`r/n ≈ 0.16–0.20`).
  - `real_repo_open.bz2`: Real repository files (`frontier/atlas/catalog.json`, `frontier/surface.tsv`, `frontier/dead-ends.tsv`, `frontier/deltas/*.md`) compressed with `bz2` (real-world non-synthetic Open/mixed blocks).
- **Guard corpora:**
  - `guard_text.bz2`: Real repository Rust source + markdown prose (`src/*.rs`, `docs/**/*.md`, `r/n >= 0.22`).
  - `guard_runs.bz2`: Heavy RLE1/RLE2 run-length blocks (`shift > 0` expansion stress).
  - `guard_onebyte.bz2`: Constant-byte blocks (16-segment RLE1 phase-rotation stress).
  - `guard_rle_adv.bz2`: Adversarial dense 4-byte RLE1 runs forcing frequent chunk & segment straddles.
  - `guard_records.bz2`: Fixed-width structured records.
  - `guard_random.bz2`: High-entropy non-Open blocks.

## 4. Arms, Instruments & Pre-Data Decision Rules

### Arms (all measured end-to-end over exact paid `Open Construct + Walk + RLE1 + CRC32`)
- `C0_ship`: Production `mibz2::bwt::OpenCells` + `mibz2::rle::unrle` + `mibz2::crc::crc32` (reference).
- `C1_matched`: Standalone matched `Narrow` + `OutQ16` + `lanes::walk` + `unrle` + `crc32`.
- `V1_aos6`: `#2361` reference `OverlaidAos6` + `Slot4` + shipped `lanes::walk` + `unrle` + `crc32`.
- `V2a_i128p8`: `Slot4` + **M1 `Inline128Pack8`** (`[u32; 8]`, 32 B/node) + shipped `lanes::walk` + `unrle` + `crc32`.
- `V2b_i128u9`: `Slot4` + **M1 `Inline128Unpack9`** (`[u32; 9]`, 36 B/node) + shipped `lanes::walk` + `unrle` + `crc32`.
- `V3a_gather`: `C1_matched` construction + **M2 `ZeroPermuteGatherRleCrc`** (contiguous `Vec<u8>` + exact CRC32).
- `V3b_spec_vec`: `C1_matched` construction + **M3 `SpeculativeL1dSlabRleCrc`** (vectored slices + exact CRC32).
- `V4_comp_contig`: **Full Composition** (`Slot4` + winning `Inline128` + M2 `ZeroPermuteGatherRleCrc`, contiguous `Vec<u8>` + CRC32).
- `V5_comp_vec`: **Full Composition** (`Slot4` + winning `Inline128` + M3 `SpeculativeL1dSlabRleCrc`, vectored slices + CRC32).
- `V5_comp_stitch`: `V5_comp_vec` plus explicit contiguous `Vec<u8>` copy (pricing stitch cost directly).

### Measurement Contract
- **Deterministic Callgrind (`valgrind --tool=callgrind`):** `L1=32768,8,64`, `LL=2097152,16,64` (2 MiB L3) and `LL=262144,8,64` (256 KiB L2) on `open_low_rn`, `open_mid_rn`, `open_dense_rn`, `real_repo_open`, `guard_runs`. Reports exact `Ir`, `D1mr`, `DLmr`, `DLmw`, `Bc`, `Bcm` per stage (`Pass1`, `Induced`, `Wire`, `Walk`, `RLE1+CRC`, `Total`).
- **Disassembly (`objdump -d`):** Instruction count, stack frame/spills, `vzeroupper` count for `eliminate` and `walk`.
- **Memory accounting:** Exact peak bytes allocated across `edges`, `endpoint.stack`, `lanes.arena`, `raw_buf`, and `out`.
- **Paired timing:** `taskset -c 0`, `CLOCK_THREAD_CPUTIME_ID`, `n = 11` rotating Latin-square rounds (`1` warmup discarded), **both `default` and `JCC-32B`** (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), **both `WARM` and `COLD64M`** (64 MiB L3 eviction). Cell validity bar: `IQR/median <= 0.08` (otherwise reported as `NOISY`, never promoted to PASS). Bootstrap 95% CI on paired per-round ratios (`10,000` resamples, fixed seed).

### Frozen Decision Rules
- **Rule 0 (Exactness & Safety):** 0 mismatches across all exhaustive, adversarial, and corpus checks; `#![forbid(unsafe_code)]`; `clippy -D warnings` clean.
- **Rule 1 (M1 `Inline128Overlay`):** PASS if `I8` or `I9` cuts `Induced` `Ir` by `>= 25%` vs `C1_matched` and `>= 10%` vs `V1_aos6` at `<= 1.00x` extra heap (`0 B` outside `edges`), and beats `C1_matched` on Open `C+E+R` `JCC-32B COLD64M` CPU (`CI_hi < 0.96`) on `open_low_rn` and `open_mid_rn`.
- **Rule 2 (M2/M3 `Gather` & `SpecSlab`):** PASS if M2 or M3 cuts `Walk+RLE1+CRC` `Ir` by `>= 10%` or `2 MiB` L3 `DLmr+DLmw` by `>= 20%`, beats `C1_matched` on `JCC-32B COLD64M` CPU (`CI_hi < 0.97` contiguous M2 / `< 0.94` vectored M3), and stays `<= 1.03x` on `guard_runs`, `guard_onebyte`, and `guard_rle_adversarial`.
- **Rule 3 (Full Composition `V4`/`V5`):** PASS if composed `V4_comp_contig` or `V5_comp_vec` cuts total Open `C+E+R` `Ir` by `>= 12%` vs `C1_matched` and achieves disjoint `JCC-32B COLD64M` CPU speedup (`CI_hi <= 0.90` on `open_low_rn` and `open_mid_rn`) at `<= 1.00x` extra heap and `<= 1.03x` on all guard corpora.

## 5. Finite Budget & Stop Rule

- **Time budget:** At most 90 minutes wall-clock (departing cleanly before `21:15Z`, ahead of the `21:31Z` custody deadline).
- **Rescue budget:** At most 2 Callgrind/disassembly-guided rescue iterations if an arm exposes a fixable bottleneck; preserve all failed arms and negative evidence append-only.
- **Scope boundary:** Standalone research crate only. Any production adoption or i9-10900K C6 queue work is handed off via an explicit next action in the delta and report, never edited into root `src/` under this investigation.
