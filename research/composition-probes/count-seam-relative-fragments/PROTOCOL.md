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

---

## 5. Phase 2 Recovery & Amended Protocol (Frozen Append-Only, Post-#3173 / #3178 / #3183)

**Continuation pin:** `a61c06378` (`origin/master`), cherry-picking preserved snapshot `5ea1f1719330` verbatim.
**Reason for amendment (reconsidering premises after #3173/#3178/#3183):**
1. The preserved snapshot `5ea1f1719330` established exactness on 38,226 exhaustive short words + adversarial blocks + all 431 Wikidata blocks, proved `DIRECT-SLAB-TAPE` loses post-build (`1.47×` vs `M0`), and showed a post-build CPU saving for `CSRF-v2-SLICE` (`0.868×` vs `M0` on matched graphs). However, end-to-end `CSRF-v2` lost against shipped `BASE-OPEN` because (a) its prototype builder used slow `INDUCE=false` tile tracing (`~650 ms` CPU vs shipped `endpoint.rs` `~170 ms` CPU), (b) `counts.rs` ran 2–3 separate passes over all 16.3M run records (`51–64 ms` CPU), and (c) `ablation.rs` timed via 10 ms `/proc/self/stat` ticks under 12-peer CPU contention.
2. PR `#3178` (`deferred-placement`, physical i9 **SUPPORTED** strict reversal) proved that direct deferred placement (`W`) is free to the reader at coarse cuts (`~193` pieces/block: `W 31.90 ms ≈ E 31.75 ms`, beating gather `J` by `18.98 ms`, with `0.51 GB` vs `0.76 GB` IMC traffic) while fine cuts cost `184 ms`. `CSRF-v2` emits only `~16.9` pieces/block (`max 16` segments/block) — `11×` coarser than `#3178`'s free regime.
3. PR `#3183` established that separate construction/discovery passes cancel downstream gains: any viable mechanism must acquire sparse count sites and coarse fragments **during acquisition** and beat shipped `BASE-OPEN` end-to-end with every stage charged.

### 5.1 Phase 2 Mechanism: Zero-Split, Zero-Extra-Pass Fused Endpoint-Induction CSRF (`FUSED-ENDPOINT-CSRF`)

All code remains `#![forbid(unsafe_code)]` inside `research/composition-probes/count-seam-relative-fragments/` with zero `src/` edits:
1. **Unmodified Endpoint Induction (`INDUCE = true`) + `OutQ`:** Port shipped `Open`'s safe `endpoint.rs` (`Narrow`/`Wide` arena elimination + `Dictionary`) and `outq.rs` (`Slot8` + `OutQMeta` + `ReaderOf`) into the standalone probe, with **zero thick-strip splits for count candidates $D$**.
2. **Zero-Extra-Pass Sparse Count Discovery Fused into Acquisition:**
   - **Pass 1 (`diag_runs` fused into `OutQ` Pass 1):** Using a monotonic F-bucket cursor `cur_f`, collect diagonal runs (`a == cur_f`, 4.14% of records) directly inside `Open` Pass 1 without maintaining a `seen[256]` array, reading `thin_of(cur_f) + thick_rows[cur_f]` only at the $\le 256$ bucket crossings.
   - **Histogram accounting (both reported explicitly):**
     - `FUSED-HIST`: uses byte counts already computed by `runs::front` (which is crate-private under `--features moonshot` but already paid in MTF inside `src/runs.rs`).
     - `PAID-HIST`: explicitly charges a 1-pass histogram scan over `records` so no uncharged subsidy is assumed outside `src/`.
   - **Sparse Target Resolution (`O(|diag_runs|)` + $O(|D| \log |S_a|)$):** Compute `targets[a] = r3 - col[a]` via 3 diagonal ranks + 3 selects. For each target, binary search byte `a`'s thick strips (`image_order[start_a..end_a]`, sorted by `s.to`):
     - If inside a thick strip `s`: resolve `r4` in $O(\log |S_a|)$ and trace `LF` backwards through thick strips (`x -> s.to + (x - s.from)`) to the unique owning retained node `u` and exact byte offset `off >= 1` inside `edges[u]`'s emitted word.
     - If in a thin gap: compute exact `thin_rank = target_rank - thick_before` in $O(\log |S_a|)$ and harvest retained node `u` (`off = 0`) during `wire_fwd_edges` **only** for the sparse subset of bytes `a` with `thin_targets[a]` non-empty (leaving all other bytes on the unmodified fast `ReaderOf::wire` loop).
3. **Evaluated Arms (Paired & Shuffled):**
   - `SHIPPED-BASE-OPEN`: Unmodified `mibz2::bwt::OpenCells` + `Segmented` + `rle::unrle` + `crc::crc32` + ordered `fold`.
   - `FUSED-DENSE-CTRL`: Matched control using the exact same ported `endpoint.rs` + `OutQ` builder + shipped-style 4-lane `4 KiB`-slab dense walk + `rle::unrle` + `crc::crc32` + ordered `fold` (isolating probe-vs-crate constant factors from the CSRF mechanism).
   - `FUSED-CSRF-SLICE-SEG`: Fused zero-split `endpoint.rs` + `OutQ` + fused `D` + 4-lane direct segment-buffer emission (supporting multi-offset `(node, off)` tags inside long words) + in-place sparse RLE1 + L2-hot per-segment `zero_crc` + $O(16)$ GF(2) settle + zero-copy coarse `CarryFold`.
   - `FUSED-CSRF-SLICE-L1`: Same fused builder + 4-lane `4 KiB` L1d-hot lane slabs with incremental L1d-hot `crc::update_with` on each 4 KiB flush into the 16 segment buffers + $O(16)$ GF(2) settle + zero-copy coarse `CarryFold`.
   - `FUSED-CSRF-CONTIG`: Faster of the two slice emitters + exact-extent single-pass contiguous scatter + contiguous `fold` (zero re-CRC).

### 5.2 Phase 2 Exactness Gate (Mandatory Before Timing)

1. All 38,226 exhaustive short words (quaternary $n=1..7$, binary $n=1..13$, valid bytes + CRC + exact `TruncatedRle1` error parity) through `FUSED-ENDPOINT-CSRF` (both Open-forced and non-Open).
2. Adversarial synthetic blocks specifically exercising: (a) count candidate inside a thick strip (`off >= 1`), (b) multiple count candidates inside the **same** thick excursion word, (c) overlapping `aaaaa` / `aaaabbbb` crossing thick/thin boundaries, (d) primary inside `aaaa` or on a count byte, (e) `count = 0` and `count = 255`, (f) truncated RLE1 tail inside a thick strip and at `orig_ptr`.
3. Full 431-block pinned Wikidata ×1 exact byte-for-byte parity (`209,700,196 B`), exact per-block CRC-32, exact 12-stream combined CRC-32, and exact ×1 (`9775254206421024466`) / ×4 (`2207528678264994632`) carry folds.
4. High-count-density synthetic stress sweep (0.005% to 5% count density) measuring scaling and break-even count density.

### 5.3 Phase 2 Measurement & Frozen Decision Rules

- **Clocks:** Monotonic wall (`Instant::now()`) AND exact nanosecond thread CPU time (`/proc/thread-self/schedstat` field 1, immune to 10 ms jiffy quantization and `#3151` multi-thread process-clock staleness).
- **Sampling:** 1 warmup + **7 shuffled paired rounds** on 1T (431 blocks + isolated 233 Open blocks) and 2T ordered-loan pipeline (2 workers × 2 reusable loans → 1 ordered reader, 431 blocks). Report medians, `[min, max]` paired ratios, and wins out of 7.
- **Frozen Decision Rule:**
  - **POSITIVE / I9-CANDIDATE:** `FUSED-CSRF-SLICE` beats `SHIPPED-BASE-OPEN` on $\ge 6/7$ paired rounds by $\ge 5\%$ end-to-end post-MTF thread CPU time (1T) AND $\ge 5\%$ 2T ordered-loan wall time, with exact parity and bounded working set (explicitly noting whether win holds under `PAID-HIST` as well as `FUSED-HIST`).
  - **PARTIAL / BOUNDED:** Beats `FUSED-DENSE-CTRL` by $\ge 5\%$ on $\ge 6/7$ rounds, or wins only under `FUSED-HIST` or only on `SLICE` (not `CONTIG`) — record exact sub-stage ledger and break-even condition.
  - **SCOPED NEGATIVE / STOP:** Net end-to-end gain $< 5\%$ or loss vs `SHIPPED-BASE-OPEN` and `FUSED-DENSE-CTRL` — record honest scoped STOP identifying the exact irreducible cost consuming the saving.

