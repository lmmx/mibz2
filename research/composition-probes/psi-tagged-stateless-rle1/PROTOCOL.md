# Protocol: `decoder-composition--psi-tagged-stateless-rle1`

**Investigation:** `decoder-composition--psi-tagged-stateless-rle1`
**Mechanisms:** `psi-tvector-bit30-stateless-rle1-segments`, `psi-tagged-direct-rle1-crc-combine-delivery`
**Base pin:** `origin/master` `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`
**Draws on:**
- `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/count-candidate-route` (T7 zero-index Psi-table sparse RLE1 count acquisition)
- `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/island-loans-i9` (PR #3053/#3090 physical i9 supplied island + sparse-count destination)
- `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/loan-residency` (PR #3101 cyclic extent certificate and L3 residency bounds)
- `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/deferred-placement` (PR #3102 row-ordered unplaced slices and 0..7-byte word-carry fold)

## Question

Can tagging exact accepted RLE1 count vertices directly in bit 30 of `bwt::build`'s `Psi` `TVector` (via zero-index T7 backward-extension acquisition with virtual terminal-candidate `RunUnfinished` certification and Persistent III's 16:52 vertex-replacement theorem, 0 B extra table) turn 32-lane `room_segments` into a stateless, context-free direct post-RLE1 and L2-hot GF(2)-CRC emitter (zero pre-RLE1 buffer, zero 5-state RLE1 automaton, zero seam reconciliation, zero second-pass `rle::unrle`, exact pre-walk output extent), and how does its complete acquisition-to-delivery cost ledger (contiguous gather vs zero-gather slice delivery) compare against shipped `Segmented+unrle`, shipped `OpenCells+unrle`, hybrid `Open+PsiTag`, and `island-loans-i9` across Wikidata, irregular non-Open corpora (`records.bz2`, `random.bz2`), and high-RLE1 streams?

## Contract (Frozen Before Any Timing)

1. **Isolation & Safety:** No edits to repository `src/`, root `Cargo.toml`, or production defaults. Standalone safe-Rust (`#![forbid(unsafe_code)]`) crate under `research/composition-probes/psi-tagged-stateless-rle1/`, compiled with `cargo build --release` on the workspace Rust toolchain.
2. **Exactness & Malformed-Input Gate (must pass 100% before any timing):**
   - Exhaustive small-word verification: all binary words `len 1..=13` (16,382 cases), all ternary words `len 1..=8` (9,840 cases), all `{0, 1, 4, 255}` words `len 1..=6` (5,460 cases). Both valid output (exact bytes + exact CRC-32/BZIP2 + exact wrapping little-endian `u64` fold) and malformed `ErrorKind::RunUnfinished` parity against reference `bwt::Plain` + `rle::unrle_scalar`.
   - Adversarial & periodic suite: monochromatic `a^k` (`k = 1..512`), `aaaa\x00`, `aaaa\xff`, `aaaaa`, `aaaaaaaaa`, `aaaabbbb\x00`, `aaaabbbb\x05`, `abababab`, 500 seeded random high-RLE1 blocks (lengths 100..50,000) including intentional `RunUnfinished` truncations, verifying exact clean fallback on multi-cycle/periodic columns and exact parity across all arms.
   - Full real-corpus exactness: byte-for-byte, per-block CRC-32/BZIP2, combined stream CRC, and wrapping little-endian `u64` fold parity (with 0..7 byte carry across arbitrary slice boundaries) across:
     - **Wikidata x1:** `corpora/wikidata.bz2` (431 blocks, 209,700,196 decoded bytes, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`).
     - **`records.bz2`:** `research/pooled-division/corpora/records.bz2`.
     - **`random.bz2`:** `research/pooled-division/corpora/random.bz2`.
     - **High-RLE1 synthetic corpus:** deterministic bzip2-compressed multi-block stream with dense `aaaa+count` runs (~10–30% RLE1 expansion).
3. **Arms (all in one binary, warm, paired interleaved shuffled rounds, deterministic PRNG seed):**
   - `Stock-Seg-Shipped`: shipped `mibz2::bwt::Segmented` (`build_lf` + `walk_back_room` + `assemble_reversed`) + `mibz2::rle::unrle` + `mibz2::crc::crc32` + ordered u64 fold.
   - `Stock-Seg-Psi`: matched safe-Rust `build_psi` + safe 32-lane `room_segments` (no count tag) + `assemble` + `mibz2::rle::unrle` + `mibz2::crc::crc32` + ordered u64 fold.
   - `PsiTag-Contig-PostCRC`: safe `build_psi` + T7 bit-30 `COUNT` tag + stateless 32-lane direct post-RLE1 walk + `assemble` into exact `n_post` contiguous buffer + `mibz2::crc::crc32` + ordered u64 fold.
   - `PsiTag-Contig-FusedCRC`: same + L2-hot per-segment PCLMULQDQ CRC-32 + GF(2) `crc32_combine` (zero post-walk CRC pass).
   - `PsiTag-Slice-FusedCRC`: same + zero-gather slice-ordered delivery directly to ordered reader with 0..7-byte carry fold (zero `assemble` gather, zero pre-RLE1 buffer, zero `rle::unrle`, zero post-walk CRC pass).
   - `Stock-Open`: shipped `mibz2::bwt::OpenCells` + `mibz2::rle::unrle` + `mibz2::crc::crc32` + ordered u64 fold (context + hybrid admission baseline).
   - `Hybrid-Open-PsiTag`: routes `OpenCells`-admitted blocks to `Stock-Open` and non-Open blocks to `PsiTag-Slice-FusedCRC` (and `PsiTag-Contig-FusedCRC`), measuring end-to-end hybrid gain on mixed/irregular corpora.
   - `Island-Supplied-C` & `Island-Dense-Ref` (Wikidata x1 context): exact `island-loans-i9` arm `C` evaluation-only floor and dense reference acquisition cost in the same process for a unified acquisition-to-delivery cost ledger.
4. **Metrics & Complete Cost Ledger:**
   - Paired wall time (median + `[min, max]` / order statistics) and thread CPU (`clock_gettime(CLOCK_THREAD_CPUTIME_ID)`), plus stage-by-stage dissection (Scan+MTF, Table Build, T7 Count Acquisition, Walk+Inline-RLE1+Segment-CRC, Gather/Assemble, Post-RLE1/CRC, Fold/Delivery).
   - Exact logical bytes read/written per stage, per-worker working set, and process peak RSS.
   - 2-worker ordered-loan delivery test on Wikidata x1 to observe multi-worker transfer on this 2-vCPU VM.
5. **Decision Rules & Finite Budget:**
   - Finite budget: 7 paired shuffled warm rounds per corpus on 1T (5 rounds on 2W ordered delivery), single VM session, no physical i9 queue entry without an earned paid end-to-end gain over the actual shipped production path (`Stock-Seg-Shipped` on non-Open corpora or `Stock-Open` on Wikidata).
   - **Mechanism pass (isolated):** `PsiTag-Slice-FusedCRC` / `PsiTag-Contig-FusedCRC` must beat matched `Stock-Seg-Psi` in thread CPU by `>= 5%` with `>= 6/7` round wins while preserving 100% exact bytes, CRCs, and malformed-input parity.
   - **Production-relevance pass (non-Open):** `PsiTag-Slice-FusedCRC` or `PsiTag-Contig-FusedCRC` must beat shipped `Stock-Seg-Shipped` (`build_lf` + `walk_back_room` + `unrle` + `crc`) on `random.bz2` / `records.bz2` / High-RLE1 to justify investigating an `unsafe` port or `build_lf` hybrid; otherwise record the exact quantitative gap (`build_psi` scatter cost vs `build_lf` sequential cost vs removed `unrle`+`crc`+`assemble` bytes) as a clean structural finding.
   - **Wikidata destination ledger:** quantify the exact remaining gap between `PsiTag-*` (and `Stock-Open`) and `Island-Supplied-C` to establish which obligations disappear (`unrle`, pre-RLE1 buffer, second-pass `crc`, contiguous `assemble` gather, RLE1 seam state) and which obligations remain (`bwt::build` scatter and `n`-step `Psi` pointer chasing vs `Open`'s thick-strip elimination).

---

## Stage 2 Rescue Amendment (Frozen Before Stage 2 Implementation & Timing)

**Date:** 2026-12-13  
**Base pin:** `origin/master` `878be5afb77376ff827b1bfedcd1369b18f02cad` (post-#3173/#3178/#3183)  
**Additional mechanism:** `lf-tvector-bit30-stateless-rle1-segments`

### Why Stage 1 Failed Its Gates (`results/stage1_frozen_all.txt`, Frozen & Preserved)

Stage 1 passed 100% of exactness and malformed-input gates (31,682 exhaustive small words, 222 adversarial/segmented torture cases, all 4 corpora with 0 fallbacks), and **FAILED** both its isolated mechanism gate and production-relevance gate across all four corpora:
- `wikidata-x1` (431 blocks, 209.70 MB): `PsiTag-Slice-FusedCRC` `1479.66 ms` CPU vs matched `Stock-Seg-Psi` `1337.44 ms` (`1.0988x`, 1/7 wins) and vs shipped `Stock-Seg-Shipped` `752.81 ms` (`1.9472x`, 0/7 wins).
- `random.bz2` (3 blocks, 2.00 MB): `PsiTag-Slice-FusedCRC` `1.0026x` `Stock-Seg-Psi` (1/7), `2.4927x` `Stock-Seg-Shipped` (0/7).
- `records.bz2` (3 blocks, 2.40 MB): `PsiTag-Slice-FusedCRC` `1.1027x` `Stock-Seg-Psi` (3/7), `1.9830x` `Stock-Seg-Shipped` (0/7).
- `high-rle1-synth` (4 blocks, 3.04 MB → 8.00 MB, 134,935 counts): `PsiTag-Slice-FusedCRC` `2.3735x` `Stock-Seg-Psi` (0/7), `4.7204x` `Stock-Seg-Shipped` (0/7).

Stage 1's stage dissection pinpointed three exact structural causes:
1. **Random-scatter `build_psi` cost:** `build_psi_safe` took `263.59 ms` on `wikidata-x1` (35% of the entire shipped `Segmented` decoder) scattering randomly across 256 cache lines, whereas shipped `Segmented` builds `LF` sequentially (`build_lf`).
2. **Per-candidate `Psi` pointer chasing on dense RLE1:** `acquire_counts_psi` ran 4–8 random `Psi` lookups per candidate (`37.87 ms` on `high-rle1-synth` vs `3.13 ms` for AVX2 `rle::unrle`).
3. **Hot-loop register pressure in `walk_psi_tagged_direct`:** updating `seg_pre_steps` every tile and inlining the `COUNT` + `FUSED_CRC` branch inside the 32-lane loop slowed `Walk` by `+150..183 ms` on `wikidata-x1` (`1203–1236 ms` vs `1053 ms` in `walk_psi_plain_safe`), swamping the `~42 ms` saved from removing `rle::unrle` + `crc32`.

Additionally, two post-freeze findings on `master` reshape the premise:
- **#3178 (deferred placement i9, SUPPORTED strict reversal):** coarse cuts (~64–193 pieces/block) make direct deferred slice delivery free to the reader (`W = 31.90 ms` vs `E = 31.75 ms`), whereas fine cuts cost `184 ms`.
- **#3183 (implementation swarm):** construction/recovery must be delivered *during* already-paid acquisition without a separate full pass.

### Stage 2 Mechanism: Sequential `LF`-Table Diagonal-Interval Acquisition + Bit-30 Backward Walk

1. **Sequential `build_lf_diag_safe`:** builds `lf[i] = L[i] | (LF[i] << 8)` sequentially per `F`-bucket `fc ∈ 0..256` (matching shipped `build_lf`'s sequential write pattern). For buckets with `counts[fc] >= 4`, collects the per-symbol diagonal `D_c = { i ∈ [first[fc], first[fc+1]) : L[i] == fc }` into one reused L2-hot `Vec<u32>` during the same sequential pass (zero extra pass over `ll`).
2. **Zero-`Psi` Diagonal-Interval Quartet Acquisition (`acquire_counts_lf`):**
   - Because `LF` is strictly increasing and contiguous on `D_c`, `LF[D_c] = [lo2, lo2 + |D_c|)` = `I(c^2)`. Two binary searches on `D_c` find `D_c ∩ I(c^2)`, giving `I(c^3) = [lo3, lo3 + |D_c ∩ I(c^2)|)`, and two more binary searches give `D_c ∩ I(c^3)` (exact cyclic `c^4` rows `r0 = row(p)`).
   - Because `LF[D_c[k]] = lo2 + k`, the inverse `Psi(y) = D_c[y - lo2]` is **O(1) L2-hot array indexing**: two lookups immediately recover `r1 = row(p+1)` and `r2 = row(p+2)` with **zero `Psi` table and zero random `lf` lookups on non-quartets**.
   - Physical seam exclusion (`orig_ptr ∉ {r2, r1, r0}`), exact virtual terminal detection (`r2 == LF[orig_ptr]`), backward `LF` chaining (`d ∈ 1..=4`, stopping at `orig_ptr`), and greedy forward acceptance (`cooldown = 5`) certify `RunUnfinished` before walking a single byte.
3. **Cold-Isolated Bit-30 Backward 32-Lane Walk (`walk_lf_tagged_direct`):**
   - **Zero-quartet fast path:** when `count_rows.is_empty()`, executes a pure `START`-only (`q >= START`) backward walk with zero `COUNT` check in the hot loop, still eliminating `rle::unrle`, pre-RLE1 buffer, cold CRC, and (in slice mode) `assemble`.
   - **Tagged path:** sets `lf[r2] |= COUNT` (bit 30, 0 B extra table), excludes `COUNT` rows from random `starts`, isolates all `marked != 0` (`START`/`COUNT`) work in a `#[cold] #[inline(never)]` helper, and tracks `seg_count_delta` only on the cold `COUNT` branch (zero hot-loop counter overhead). On `COUNT` hit with `bufs[seg].len() >= 2`, overwrites the trailing `[v, c]` with `v + 2` copies of `c`; on the rare `<0.2%` case `bufs[seg].len() == 1` (`START` landed on `row(p+3)`), records `(seg, c)` in `pending_seam` and repairs `bufs[prev_seg][0]` (`v`) after the walk.
   - As each ~14 KB segment finishes (L1/L2-hot), reverses it in-place into forward text order and immediately computes `seg_crc[seg] = crc::update_with(0, &bufs[seg], kernels)`. Combines segment CRCs in forward cycle order (`cycle_order.reverse()`) via GF(2) `crc_combine`.

### Stage 2 Contract, Arms & Decision Rules

1. **Exactness & Malformed-Input Gate (100% required before any Stage 2 timing):**
   - All 31,682 exhaustive small words (binary `1..=13`, ternary `1..=8`, `{0,1,4,255}` `1..=6`), verifying exact bytes, CRC-32/BZIP2, wrapping `u64` fold, `RunUnfinished`, and periodic fallback parity for `LfTag`.
   - All 222 adversarial & segmented torture cases **plus** explicit `pending_seam` torture tests forcing `START` onto `row(p+3)` with `v ∈ {0, 1, 2, 255}` and `prev_seg.len() == 1`.
   - Full byte-for-byte, per-block CRC, combined stream CRC, and wrapping `u64` fold parity across all 4 corpora (`high-rle1-synth`, `random.bz2`, `records.bz2`, `wikidata-x1`) on every arm.
2. **Stage 2 Arms (all `#![forbid(unsafe_code)]`, in one binary, warm, 7 paired interleaved shuffled rounds, deterministic PRNG; small corpora `high-rle1-synth`, `random.bz2`, `records.bz2` repeated `10x` per round to eliminate 4 ms `/proc/thread-self/schedstat` tick quantization):**
   - `Stock-Seg-Shipped`: shipped `unsafe` `mibz2::bwt::Segmented` + `rle::unrle` + `crc32` + `fold`.
   - `Stock-Seg-LF-Safe`: matched `#![forbid(unsafe_code)]` `build_lf_safe` + `walk_lf_plain_safe` (identical `#[cold]` helper structure) + `assemble_reversed` + `rle::unrle` + `crc32` + `fold` (exact apples-to-apples safe control).
   - `LfTag-Contig-FusedCRC`: `build_lf_diag_safe` + `acquire_counts_lf` + `walk_lf_tagged_direct::<true>` + forward `gather_slices` + `fold`.
   - `LfTag-Slice-FusedCRC`: same + zero-gather 64-slice coarse deferred delivery directly to `fold_slices_ordered`.
   - `Stock-Open`: shipped `OpenCells` + `rle::unrle` + `crc32` + `fold`.
   - `Hybrid-Open-LfTag-Slice`: `OpenCells`-admitted → `Stock-Open`; non-Open → `LfTag-Slice-FusedCRC`.
   - Plus 2-worker ordered loan delivery (`2W`, 5 rounds) on `wikidata-x1` and `records.bz2` (`10x`) / `random.bz2` (`10x`).
3. **Stage 2 Decision Rules:**
   - **Mechanism pass (isolated apples-to-apples safe control):** `LfTag-Slice-FusedCRC` or `LfTag-Contig-FusedCRC` beats matched `Stock-Seg-LF-Safe` in median paired CPU and wall time by `>= 5%` with `>= 6/7` round wins on `random.bz2`, `records.bz2`, and `wikidata-x1` (and separately report `high-rle1-synth` scaling with high count density).
   - **Production-relevance / handoff gate:** if `LfTag-Slice-FusedCRC` beats shipped `Stock-Seg-Shipped` directly OR achieves an isolated `>= 5%` mechanism pass over `Stock-Seg-LF-Safe` whose gain exceeds the measured `unsafe`+`PREFETCH` gap, prepare a concrete B5/i9 handoff recommendation; otherwise record an honest scoped stop verdict detailing the exact byte-traffic and cycle ledger (what disappears vs what remains irreducible) and stop without workstation spend.

