# Frozen Experimental Protocol — `decoder-composition--rle2-executing-huff-front`

- **Claim:** `decoder-composition--rle2-executing-huff-front`
- **Mechanism:** `direct-rle2-4k-huff-lut-front`
- **Base pin (`origin/master`):** `b3770017298f3418def43242cd04c4d6223c5206` (production OSF `out-scratch-flat` + compact `u8` `SymBuf` handover `#3399` + `pooled-division`)
- **Author:** `antigravity-peer6` (session `045a798cceb2`)
- **Host class:** 2-vCPU Intel Xeon @ 2.30 GHz VM (AVX2, BMI1, BMI2, LZCNT, POPCNT, 32 KiB L1d, 256 KiB L2, 45 MiB L3; Valgrind Callgrind `D1=32 KiB 8-way`, `objdump`). VM screening only — no i9 workstation claim without a separate registered physical recipe.

## Research Question

Can a 4 KiB/table (`1024 x u32`, L1d-resident `6 x 4 KiB = 24 KiB <= 32 KiB`) RLE2-executing collective Huffman LUT — built directly from canonical code lengths in one pass with zero search, collapsing up to `K=10` consecutive `RUNA`/`RUNB` digits and literal+run sequences directly into compact `(mtf_lit, run_len)` packets without emitting `RUNA`/`RUNB` bytes, `SymBuf`, or Pass-1 `lit`/`one` bitmaps, paired with direct bitmap-free AVX2 MTF (`drain_direct_mtf_avx2`) — beat production `u8` `Huff::decode_run` + `runs::front_compact` (`S0`) in paid stage CPU, Callgrind `Ir`/`D1mr`/`Bcm`, and whole-decoder throughput (`seq` and `pool`) on pinned Wikidata (`wikidata.bz2` / `wikidata_x4.bz2`) and contrasting guard corpora (`text`, `runs`, `records`, `random`) while preserving 100% exact output bytes, CRCs, and malformed-input `ErrorKind` parity?

## Comparators & Arms

All arms are built in an isolated fat-LTO overlay (`target/rle2-executing-huff-front/`, zero edits to repository `src/` or root `Cargo.toml`) with identical compiler flags (`--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Clto=fat --cfg feature="out-scratch-flat" --cfg feature="pooled-division"`).

- **`S0` (Production Control):** Unmodified `origin/master` (`b37700172`) production compact `u8` `SymBuf` `Huff::decode_run` + `runs::front_compact` (`front_avx2_u8`) + OSF `OpenCells::invert_runs` + RLE1 + CRC (in `stage`, `seq`, and `pool` modes).
- **`R1` (Attempt 1 — Unified Branchless 4 KiB `RleHuff` + Direct Bitmap-Free AVX2 MTF):**
  - 4 KiB/table (`1024 x u32`) LUT built directly from canonical lengths.
  - Unified branchless fast path (`tag=1` pure run `K<=10`, `tag=2` `LIT(s) + [R]^k2` `K<=9`, `tag=3` `LIT(s1) + LIT(s2) + [R]^{0..2}` `K<=4`).
  - L1d-hot `[u32; 512]` (`2 KiB`) stack staging chunk drained by a zero-`vzeroupper`, `#[inline(never)]` pure-128-bit-XMM `drain_direct_mtf_avx2` directly into `Runs { runs: Vec<u16>, counts: [u32; 256] }` (zero `SymBuf`, zero bitmaps, zero `tzcnt`/`blsr`/`bzhi`).
  - Full exact fallback for `SYM256`, `EOB`, `>10`-bit codes, `BAD`, `RunTooLong`, `BlockTooLong`, `SelectorOverrun`, and `Truncated`.
- **`R2` (Attempt 1 Variant — Per-Table Mode-Specialized `RleHuff` + `K=3` Literal Packing):**
  - Selects per table at build time between `R1`'s run-collapsing mode (tables with short `RUNA`/`RUNB`) and a 3-literal-capable mode (`LIT(s1), LIT(s2), LIT(s3)` + `LIT(s) + [R]^k2`) for literal-heavy tables, avoiding any `K=2` throughput loss on `text`/`records`/`random`.
- **Attempt 2 Rescue (bounded to at most 2 justified architectural rescues after inspecting Attempt 1 Callgrind `Ir`/`D1mr`/`Bcm` and `objdump`):**
  - E.g. zero-branch instruction reduction / register-hoisted `RleHuff`, direct `OpenCells` `FoldSink` streaming (eliminating `Runs`), 2-lane interleaved `RleHuff` (hiding 4-cycle L1d load latency), or table-compiled compound MTF (`STEP16`/`PAIR16`) — registered append-only before timing.

## Corpora & Correctness Contract (Rule 0 — Mandatory Before Timing)

1. **Pinned primary corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196` decoded bytes) and `wikidata_x4.bz2` (1,724 blocks, `838,800,784` decoded bytes).
2. **Pinned contrasting guards:** `text.bz2`, `runs.bz2`, `pattern.bz2`, `records.bz2`, `random.bz2` (from repository `research/` pinned fixtures).
3. **Byte-exact & `Runs`-exact parity:** Every candidate arm must produce **bit-for-bit identical** `Runs` (`runs: Vec<u16>`, `counts: [u32; 256]`, `len`) on every block of every corpus, AND bit-for-bit identical decoded bytes + SHA-256 + block/stream CRCs against `S0` (`mibz2::decode`).
4. **Synthetic boundary & torture suite:** Single-byte block, zero-literal opening-run-only block, `alpha == 258` with frequent `SYM256` (`256`) at chunk/selector seams, `run_len == 127, 128, 255, 256, >65535`, `min_len == 1` (`K=10` pure runs), `max_len == 20` long codes, selector boundary mid-run (`50`-symbol seam).
5. **Malformed-input `ErrorKind` parity suite:** Exact `ErrorKind` match against `S0` (`mibz2::decode`) on `Empty`, `NotBz2`, `BadBlockMagic`, `Randomised`, `Truncated` (mid-header & mid-payload), `BlockCrc`, `StreamCrc`, `BadOrigPtr`, `RunTooLong` (intra-chunk, cross-chunk, and mid-batch reset), `BlockTooLong`, `SelectorOverrun`, `BadHuffmanCode`, and compound error precedence cases.
6. **Codegen audit (`objdump -d`):** Verify `0` hot-loop `vzeroupper` stalls, `0` hot-loop panics/bounds checks, and inspect CMOV/branch/spill structure.

## Measurement & Decision Rules (Frozen Before Data)

- **Timing discipline:** Paired alternating rounds (`n >= 9`, order reversed every other round) pinned to one CPU (`taskset -c 0` for 1T `stage` and `seq`; 2 CPUs for `pool w=2`). Process CPU measured via post-join `CLOCK_PROCESS_CPUTIME_ID` (zero `#3151` staleness) plus monotonic wall clock and `ru_maxrss`. Exact order-statistic 95% CI on paired ratios (`cand / S0`).
- **Deterministic microarchitectural attribution:** Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes --D1=32768,8,64 --I1=32768,8,64 --LL=8388608,16,64`) recording exact `Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`.
- **Paid accounting:** Every arm charges header parsing, Huffman/RleHuff table construction, bit acquisition, RLE2/MTF execution, slow paths/escapes, `Runs` production (and in `seq`/`pool`, full OSF BWT inversion + RLE1 + CRC + output assembly).
- **Decision thresholds (VM screening):**
  - **STRONG WIN / ADVANCE TO i9 CANDIDATE:** `wikidata` `stage` (entropy + MTF/RLE2) paired CPU ratio `<= 0.90` (`>= 10%` paid stage reduction) with upper 95% CI `< 0.92`, **and** `wikidata` `seq`/`pool` whole-decode paired CPU ratio `< 0.985` with upper 95% CI `< 0.995`, **and** no guard corpus (`text`, `runs`, `records`, `random`) regresses stage CPU beyond `1.03x` (or whole-decode beyond `1.015x`).
  - **PARTIAL / MECHANISM DEMONSTRATED:** `wikidata` `stage` paired CPU ratio `< 0.95` with upper 95% CI `< 0.97` and clean `Ir` / `D1mr` reduction, or strong corpus-specific win revealing a clear structural next lever.
  - **SCOPED STOP:** After Attempt 1 and at most 2 justified architectural rescues, `wikidata` `stage` paired CPU ratio remains `>= 0.95` (or whole-decode shows no net gain after charging table build and escapes).

## Budget

- Local VM computation only (zero workstation i9 queue spend).
- Custody deadline: `2026-12-15T15:41:58Z`; integrate or durably hand off cleanly before deadline.
