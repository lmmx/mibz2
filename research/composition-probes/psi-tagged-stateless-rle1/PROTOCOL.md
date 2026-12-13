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
