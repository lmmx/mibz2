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

## Append-Only Rescue Registration — Attempt 2 (Frozen Before Attempt 2 Timing)

### Diagnosis of Attempt 1 (`R1` / `R2`)
Attempt 1 passed 100% exact `Runs`, byte/CRC, and malformed-input parity across all 6 pinned corpora (`wikidata`, `text`, `runs`, `pattern`, `records`, `random`) and 15/15 malformed cases, and cut `text.bz2` cache misses sharply (`D1mr -35.9%`, `D1mw -44.9%`, `DLmw -40.0%`). However, early screening + Callgrind + `objdump` showed `R1`/`R2` lose decisively on `wikidata` `stage` CPU (`~204 ms` vs `S0` `~130 ms`, `1.57x`) for two exact architectural causes:
1. Moving RLE2 state (`prev_lit`, `run_acc`, `run_shift`, `bad_sh`) into the serial Huffman loop inflates each fast lookup from `11` instructions (`S0`, 0 spills) to `56` instructions (`R1`, 5 stack spills + 6 CMOVs) while sacrificing mixed `K=3` triples (`+5.66%` lookups on `wikidata`, `+10.1%` on `text`).
2. `build_bitmaps_avx2_u8` costs only `~0.4 Ir/sym`, and `tzcnt/blsr/bzhi` costs the same instruction count as unpacking `(s << 24) | total` — proving the dominant bottleneck in `front_avx2_u8` (`53.2%` of stage CPU) is the **4 `vpshufb`/literal Port-5 and critical-path latency wall**, not bitmap construction.

### Attempt 2 Rescue Arms (Registered Before Timing)
- **`P32` (32B-XOR `PAIR32` Transformation-Monoid Collective MTF on production `u8` `SymBuf`):**
  - Replaces 1-literal `STEPS32` (4 `vpshufb` + 2 `vpor` per literal) with exact **2-literal monoid composition** `MTF(s2) ∘ MTF(s1)` for all `(s1, s2) ∈ [2..=32]^2` (`97.0%` pair coverage on `wikidata`, avoiding `#3195`'s `72%/28%` `PAIR16` branch-misprediction cliff).
  - Encodes every 32-byte permutation in **32 bytes** (`p0, p1: [u8; 16]`, bit 7 = `f1` selector, so `a = p0, b = p0 ^ 0x80, d = p1, c = p1 ^ 0x80`): full `31 x 32` table is **`31.7 KiB <= 32 KiB L1d`** (`8 KiB` hot `16 x 16` core) with **0 ns runtime build cost** (`const` static table).
  - Extracts BOTH output bytes `(c1, c2)` from one `vmovd` (`nf0[1] == c1, nf0[0] == c2` holds identically for all `s2 >= 2`), halves Port-5 `vpshufb` traffic (`4.0 -> 2.0`/literal), halves MTF critical latency, merges `(t1 | t2) <= 127` checks, and emits two `u16` run records in one `u32` store.
- **`P32_2L` (2-Lane Interleaved `u8` Huffman + `P32` Collective MTF):**
  - Combines `P32` with 2-lane interleaved `u8` `Huff::decode_run` across pairs of independent blocks (targeting both halves of the entropy+MTF stage simultaneously: hiding Huffman's 5-cycle L1d load/shift latency AND halving MTF's 4-cycle Port-5 bottleneck).
- **Decision rule:** Same frozen thresholds as Attempt 1 (`stage` CPU ratio `<= 0.90` for STRONG WIN, `< 0.95` for PARTIAL, `>= 0.95` STOP; full exact `Runs`, byte/CRC, and malformed parity; verified on both `stock` and `jcc32` builds plus Callgrind `Ir`/`D1mr`/`Bcm` and `objdump` audit, plus `seq` and `pool w=2` whole-decode!).

## Append-Only Rescue Registration — Attempt 3 (Final Rescue, Frozen Before Attempt 3 Code & Timing)

### Diagnosis of Attempt 2 (`P32_XMM` / `P32_YMM` / `P24_XMM` / `P32_LEAF`)
Attempt 2 passed 100% exact `Runs`, byte/CRC, and 15/15 malformed-input parity across all 6 corpora, and confirmed the algebraic identities (`PAIR32` 32B-XOR sign-bit encoding, zero-lookup `vmovd` dual-byte extraction, 3 Port-5 ops/2 literals on YMM). However, timed screening + Callgrind + `objdump` closed `PAIR32` decisively against stock `S0` (`2 KiB` `STEPS32`):
- `P32_YMM`: `129.1 ms` vs `S0` `123.0 ms` (`1.049x` on `wikidata` `stage`), `text.bz2` Callgrind `80.50M Ir` (vs `76.46M`), `9.07M Dw` (`+1.20M` spills), `222.2k D1mr` (`+60.8k`), `391.9k Bcm` (`+105.7k`).
- `P32_LEAF` (zero-spill isolated leaf): eliminated the `+1.1M Dw` stack spills (`7.96M Dw`), yet regressed to `133.4–136.5 ms` (`1.07–1.08x`), `text.bz2` Callgrind `83.54M Ir`, `220.2k D1mr` (`+58.8k` unavoidable L1d misses from the `31.7 KiB` `PAIR32` table vs `2 KiB` `STEPS32`), and `365.8k Bcm` (`+79.6k` unpredictable pair-boundary / word-boundary branches).
- `P24_XMM`: `142.8 ms` (`1.160x`), killed by `460k Bcm` despite `-37k D1mr`.

### Attempt 3 Rescue Arms (Registered Before Code & Timing)
Pivoting from MTF fusion to the untouched **entropy-acquisition + zero-copy compact `u8` handover + equal-core pool (`PSHL`)** composition (building directly on `#3196`'s proven safe BMI2 2-lane leaf and `F_avx2_5n_64b` finder, now under `#3399`'s compact `u8` `SymBuf` and `src/pooled.rs` where block-magic discovery is already paid once across workers):
- **`H1L_DIR` (1-Lane Direct-`SymBuf` Compact `u8` Huffman):** Ablation isolating zero-copy direct-window writes (`&mut [u8; CHUNK_LEN]` sliced directly inside persistent `SymBuf.bytes`, zero `1 KiB` `chunk` staging, zero `extend_from_slice` memcpy, zero `Patches` array) from 2-lane interleaving.
- **`H2L_CHK` (2-Lane `RegimeAware` `chunk`-Staged Compact `u8` Huffman):** Direct port of `#3196`'s `B=10` `multi` / `B=9` `!multi` 2-lane BMI2 leaf onto production `CompactBlock` / `SymBuf` (isolates 2-lane ILP alone under `u8` handover).
- **`H2L_DIR` (2-Lane `RegimeAware` Direct-`SymBuf` Compact `u8` Huffman):** Composes `#3196`'s zero-call `#![forbid(unsafe_code)]` BMI2 2-lane `RegimeAware` (`B=10` multi / `B=9` `!multi` packed contiguous `u32` root arena) with fixed-window direct-`SymBuf` writes (zero `chunk` staging, zero `memcpy`, zero `Patches`, zero hot-loop stack spills, `0` non-finder `vzeroupper`).
- **`PSHL_2L` (Fully Paid Equal-Core Pool with `F_avx2_5n_64b` + Paired-Block `H2L_DIR` -> Unmodified `decode_owned`):** Replaces `src/pooled.rs`'s `F4_scalar` `find_blocks` with `F_avx2_5n_64b` (parallel stripe scan) and pairs adjacent candidate blocks `(i, i+1)` inside each pool worker using `H2L_DIR` (zero extra discovery tax), handing finished `CompactBlock`s straight into unmodified production `decode_owned` (`Runs::front_compact` + OSF BWT + RLE1 + CRC) with exact fallback to `decode_parallel` on any chain mismatch/error.
- **Measurement scopes & decision rule:**
  - `huff` (paid discovery + header + Huffman -> `CompactBlock` / `SymBuf`), `stage` (`huff` + `Runs::front_compact`), `seq` (1T whole decode), and `pool` (fully paid equal-core `decode_pooled` at `w=1` and `w=2`, comparing `PSHL_2L` vs unmodified `mibz2::pooled::decode_pooled` `S0`).
  - Both `BASE` (`stock`) and `JCC-32B` (`-Cllvm-args=-x86-branches-within-32B-boundaries`) builds, `n >= 9` alternating paired rounds (`taskset -c 0` for 1T), exact order-statistic 95% CIs, Callgrind (`D1=32 KiB 8-way`), and `objdump` audit.
  - Same frozen thresholds: `huff` or `stage` strong win (`<= 0.90` stage or `<= 0.88` huff + clean `pool` whole-decode win `< 0.985` with upper 95% CI `< 0.995` and no guard corpus regressing `> 1.03x` stage / `> 1.015x` whole-decode) -> ADVANCE TO i9 CANDIDATE; partial (`< 0.95` huff/stage or corpus-specific win) -> PARTIAL; otherwise SCOPED STOP.

