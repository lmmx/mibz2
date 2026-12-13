# Frozen Protocol: Count-Seam Relative Fragments and Hybrid Literal-Island Placement Ledger

**Investigation:** `decoder-composition--count-seam-relative-fragments`  
**Mechanisms:** `count-seam-relative-fragment-evaluation`, `hybrid-literal-island-placement-ledger`  
**Base pin:** `10938db38` (`origin/master`)  
**Draws on:** `research/composition-probes/island-loans-i9`, `research/composition-probes/loan-residency`, `research/composition-probes/deferred-placement`  
**Corpus pin:** `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B compressed, 12 streams, 431 blocks, 209,700,196 B decoded; ×4 = 1,724 blocks, 838,800,784 B decoded, 8-byte little-endian carry fold `2207528678264994632`).

## 1. Bounded Question

1. **Constructive anatomy of the 301 MB supplied island programme (PR #3053 / #3090):** Across all 431 pinned Wikidata blocks (partitioned into Open-admitted vs non-Open/irregular blocks), what fraction of `island-loans-i9`'s 301.3 MB (×4) / 75.3 MB (×1) supplied programme is genuinely reused wide-excursion structure versus un-reused literal islands and per-32B literal commands?
2. **Count-seam relative fragment evaluation (`CSRF`):** Can partitioning block inversion into strictly **count-free relative fragments** bounded by sparse RLE1 count-candidate cuts $D = \Psi^4(\bigcup_a I(a^4))$ plus stride anchors—resolving ALL RLE1 expansions, overlaps (`aaaaa`, `aaaabbbb`, cyclic wrap-around), and truncated-tail errors exclusively at fragment seams in $O(|C|)$ time without replaying any fragment, verifying exact block CRCs via L2-hot local CRC + GF(2) `crc32_combine`, and settling final output placement late—preserve the low-traffic evaluation regime across **all 431 Open and non-Open blocks** without constructing the 301 MB intermediate programme, dense RLE1 scan, full-block CRC pass, or out-of-order chunk permutation/tail-shift?
3. **Complete acquisition-to-delivery cost ledger:** On identical hardware, build flags, and exact-output contracts (byte-exact output, real RLE1 expansion, real block & combined stream CRC-32, and ordered 8-byte carry fold), how do five complete paths compare end-to-end (charging every stage from compressed symbols / MTF runs through delivery):
   - `BASE-OPEN`: Shipped `mibz2` (`OpenCells` + `Segmented` fallback + dense `rle::unrle` + `crc::crc32` + ordered 8-byte fold).
   - `REF-ISLAND-C`: Reference `island-loans-i9` (`Lap::new` + `Tape::from(&l, 2)` + `Cursor::classify` + `Cursor::attach` + `Cursor::direct` + `crc32` + fold), separating paid construction from supplied evaluation.
   - `CSRF-SLICE`: Count-Seam Relative Fragments with **zero-copy ordered slice-loan delivery** (8-byte carry fold across fragment/seam slices, zero contiguous gather copy, zero dense `temp`, zero dense `unrle`, zero full-block CRC pass).
   - `CSRF-CONTIG`: Count-Seam Relative Fragments with **single-pass exact-extent contiguous scatter** (settled exact `expanded_len` pre-allocation, ~44 contiguous `memcpy` + seam fills into `out`, zero re-CRC).
   - `DIRECT-ISLAND-TAPE`: Direct run-exchange island-tape constructor (reusing Open's thick-strip spelling slab without dense `Lap` or `HashMap<Vec<u8>>`, coalescing thin runs into literal islands, attaching sparse $D$ count stops) + `island-loans-i9`'s `Cursor::direct` evaluator + `crc32` + fold.

## 2. Exactness & Safety Contract (Mandatory Gate)

All candidate arms are `#![forbid(unsafe_code)]` (pure safe Rust, zero B5 unsafe surface) and MUST pass:
1. **Exhaustive short-word RLE1 & count-seam theorem check:** Bit-for-bit parity (both valid expanded bytes + CRC-32 AND exact `TruncatedRle1` error parity) against `mibz2::rle::unrle_scalar` + `mibz2::crc::crc32` on ALL $4^n$ quaternary words ($n = 1..8$) and ALL $2^n$ binary words ($n = 1..14$), covering every overlap (`aaaaa`, `aaaabbbb`, `aaaabbbbb`, count=0, count=255, cyclic wrap-around `aaaa`, and truncated tails).
2. **Adversarial full-block synthetic torture tests:** Multi-hundred-byte blocks with dense overlapping `aaaa` chains, primary inside `aaaa`, primary at a count byte, count=0, count=255, and truncated tails tested through both the Open-style count-seam path AND the non-Open/irregular count-seam path.
3. **Full pinned Wikidata parity:** Exact byte-for-byte match against `mibz2::decode` on all 431 blocks (209,700,196 bytes), exact per-block CRC-32, exact 12-stream combined CRC-32, and exact 8-byte carry fold (both ×1 and ×4 matching `2207528678264994632`).

Any parity failure voids timing for that arm.

## 3. Measurement & Decision Rules (Frozen Before Running)

- **Environment:** Dedicated local 2-vCPU x86-64 VM (AVX2, PCLMULQDQ), Rust 1.100.0, `--release --locked` `libmibz2` (`--features moonshot` for read-only `Runs::records()` access, zero `src/` edits), probe compiled with `rustc --edition 2021 -O -C target-cpu=native`. VM timings are comparative mechanism/ledger evidence on this host, NOT physical i9-10900K wall-clock predictions or production adoption claims.
- **Repetitions:** Warmup 1 pass + 5 paired rounds across all evaluated arms (median and min/max reported) on ×1 (431 blocks, 209.7 MB) single-threaded AND 2-threaded worker-pool ordered-loan delivery (matching `island-loans-i9`'s 2-loan-per-worker ordered reader structure), plus stage-by-stage breakdown (`scan`, `mtf_runs`, `count_discovery`, `graph_build`, `frag_emit_and_crc`, `seam_settle_and_combine`, `contig_scatter`, `deliver_fold`).
- **Memory & Traffic Ledger:** Measure exact logical intermediate programme bytes, per-block peak working set, and exact logical read+write byte passes per block (separating Open-admitted vs non-Open blocks).
- **Decision / Falsification Criteria:**
  1. **Obligation elimination test:** Quantify exact reduction in logical full-block byte passes (target: eliminate dense `temp`, dense `unrle`, chunk-permute, tail-shift, and full-block CRC pass: $\ge 3\times$ reduction in post-build logical traffic vs `BASE-OPEN` on `CSRF-SLICE`, and elimination of $\ge 90\%$ of the 301 MB intermediate programme).
  2. **Total-cost test (post-build & end-to-end):** Test whether `CSRF-SLICE` and/or `CSRF-CONTIG` beat `BASE-OPEN` on (a) post-build emission-through-delivery time (isolating the evaluation/placement mechanism cleanly from our prototype builder vs shipped `endpoint.rs`), AND (b) total end-to-end acquisition-to-delivery time when using matched construction cost, AND (c) whether `DIRECT-ISLAND-TAPE` beats or loses to zero-tape `CSRF` once construction is paid.
  3. **Preserve negative results:** If any arm (such as `DIRECT-ISLAND-TAPE`, or `CSRF-CONTIG`'s scatter copy, or `trace` vs `endpoint.rs` construction, or high-count-density blocks) loses on total cost, record the exact sub-stage cost that consumed the saving and state clearly which obligations disappeared and which remain irreducible.

## 4. Finite Compute Budget

- Single bounded cloud-VM investigation within the 2-hour lease; zero workstation queue submissions, zero `src/` production edits.
