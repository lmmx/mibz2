# Protocol: Two-Stack Writer Economics and Evaluation Headroom Bound

- **Claim / Investigation:** `decoder-composition--two-stack-writer-economics`
- **Mechanism:** `two-stack-writer-economics-2x2-bound`
- **Base commit:** `bc8fb453e4a722569ada73b38088a68fde6bdd95` (`origin/master`)
- **Pinned sources drawn on:**
  - `326bdb12618d252330d3ecc4d7080ab5060f3c8b:research/foundations/two-stacks/README.md` (two-stack reference construction and `Reader<8>`)
  - `1229a0eb3b7adf805937b685d409694a4788d917:research/composition-probes/two-stack-direct-output/` (existing direct paired-span output evaluation; reused rather than duplicated)
- **Frozen:** 2026-12-12, prior to running any timing measurement.

## Research Question

The `326bdb12` two-stack reference compresses the BWT interval exchange to `23.35M` wire states / `8.20M` rules (`t=0`, single-row) or `2.67M` wire states / `1.05M` rules / `827,858` external reports (`t=16`, Open-equivalent), yet `1229a0eb` observed that even the fastest direct-span writer (`report_inline16_slab` at `t=16`) still took `2574.3 ms` post-entropy (`1438.6 ms` emit+deliver, including ~`500 ms` of scalar C++ RLE1+CRC) against `871.6 ms` for full end-to-end `mibz2::decode` (1T) on the same 431 Wikidata blocks.

That measurement conflated three separate questions:
1. How much of the gap comes from **grammar construction** (`Source` + `Solver`), how much from **evaluation preparation** (`Reader<8>` / phrase materialisation / port tables), how much from **grammar traversal & dependent loads**, and how much from **unmatched scalar RLE1+CRC** vs `mibz2`'s SIMD AVX2 RLE1 + PCLMULQDQ CRC-32?
2. When grammar construction is **supplied free** (while still charging the grammar's **actual delivery footprint**, **final ordering and placement**, **matched AVX2 RLE1 expansion**, **matched PCLMULQDQ CRC-32**, and **delivery**), how much evaluation headroom remains for direct-span evaluation (both working writers reused from `1229a0eb` and explicitly labelled **idealised direct-span bounds**)?
3. What measured **break-even targets** (in ns/byte, ns/visit, footprint bytes, and construction budget) does this 2×2 + Open decomposition hand to the synthesis lane and companion investigations (shared spelling, whole-span reverse emission, cheaper constructors)?

## Experimental Design (2×2 Crossing + Idealised Bounds + Matched Open)

### Stage 0: Start with Supplied-Grammar Direct Arms and Idealised Bounds (Headroom First)
Measure the **Supplied grammar** row first on `w00` (37 blocks, 19.80 MB decoded) and full `wikidata.bz2` (431 blocks, 209.70 MB decoded, 233 large blocks), with all arms using the **exact same production SIMD RLE1+CRC kernel** (`mibz2::rle::unrle` AVX2+BMI1 + `mibz2::crc::crc32` PCLMULQDQ via thin FFI staticlib; zero custom CRC fusion or sparse-edit plumbing):

- **Supplied-grammar working direct-span arms (reused from `1229a0eb`):**
  - `S_direct_fwd_flat` (`t ∈ {0, 16}`): Pre-built `Book` + `output` + `rev_terminal` supplied; zero prep; direct forward fill into reusable `pre_rle` buffer (eliminating `Reader<8>` and `reverse(s)`) + matched AVX2 RLE1 + PCLMUL CRC + fold.
  - `S_direct_fwd_lazy16` (`t ∈ {0, 16}`): Same with lazy 16-byte rule memoisation.
  - `S_direct_report_inline16` (`t = 16`): Reused `1229a0eb` unique-Report `inline16 + spelling` + `rev_step[m]` (3-load walk, supplied `Book`; prep timed separately as `prep_ms` AND also supplied in the fused bound below).
- **Supplied-grammar IDEALISED direct-span arms (explicitly labelled BOUND, NOT working decoders):**
  - `BOUND_t16_fused2load_1lane`: Supplied pre-expanded `WordSlot[nrep]` + `spelling` + fused `PortStep[m]{next_x, report_id}` (eliminating the redundant `rev_terminal[y]` 3rd dependent load); 1-lane walk into `pre_rle` + matched AVX2 RLE1 + PCLMUL CRC + fold. Charges full `PortStep` + `WordSlot` + `spelling` delivery footprint (`242.8 MB` on 431 blocks).
  - `BOUND_t16_fused2load_4lane`: Same supplied `t=16` fused grammar + 4 supplied quarter-block `(port_x, pre_rle_offset)` anchors; 4-lane interleaved MLP walk writing directly to exact pre-RLE1 offsets + matched AVX2 RLE1 + PCLMUL CRC + fold. Isolates single-lane dependency latency from grammar/port-table representation cost.
  - `BOUND_ordered_t16_phrases`: Idealised direct-span bound with ZERO dependent port lookups — supplied ordered `report_id[26.58M]` stream (`106.3 MB`) + `WordSlot[nrep]` + `spelling` (`30.2 MB`), sequential span copy into `pre_rle` + matched AVX2 RLE1 + PCLMUL CRC + fold.
  - `BOUND_ordered_flat_rle`: Absolute evaluation floor for any pre-RLE1 span producer — contiguous pre-RLE1 stream -> matched AVX2 RLE1 + PCLMUL CRC + fold (also paired with `BOUND_footprint_stream_t0` / `BOUND_footprint_stream_t16` which additionally stream-reads the actual `Book` delivery footprint: `479.8 MB` at `t=0` or `73.3 MB` at `t=16`, pricing pure memory-bandwidth cost of carrying the grammar).

### Stage 1 & Stage 2: Full 2×2 Matrix + Matched Fully Paid Open
Cross **Grammar** ∈ {`Supplied`, `Real`} × **Evaluation** ∈ {`Existing (Reader<8>)`, `Direct-span (working)`, `Idealised Direct (BOUND)`} at `t ∈ {0, 16}` (plus `t ∈ {1, 4, 8}` on `w00` for continuity with `1229a0eb`), alongside:
- **Scalar-delivery bridge row:** `ref_packed` and `report_inline16_slab` with `1229a0eb`'s scalar C++ RLE1+CRC on the same host, quantifying the exact scalar-vs-SIMD delivery delta so every number ties back to `1229a0eb`.
- **Matched fully paid Open (`mibz2` 1T, same host, same `w00.bz2` and `wikidata.bz2`, exact CRC + consumer fold):**
  - Full `mibz2::decode` (1T, end-to-end: Huffman + MTF/RLE2 + Open construct + Open 4-lane walk + stitch + AVX2 RLE1 + PCLMUL CRC + fold).
  - Stage decomposition via `mibz2`'s `ideal-parts` + `scan-oracle` (measuring: full end-to-end, post-entropy = `scan+mtf` supplied, evaluation-only = `scan+mtf+construct` supplied, and `rle1+crc` isolated), plus direct `OpenCells` walk-only vs construct-only timing on the exact same blocks.

## Inputs, Correctness Contract, and Accounting Rules

- **Pinned corpora (materialized from `origin/bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`):**
  - `w00.bz2`: SHA-256 `010e1c5f1099537ae7b989fd2d73280fb21b2f6d443ea909dd699c6eda809b24` (37 blocks, 22 large blocks, 19,800,435 pre-RLE1 bytes, 19,800,013 decoded bytes).
  - `wikidata.bz2`: SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks, 233 large blocks, 209,706,557 pre-RLE1 bytes, 209,700,196 decoded bytes).
- **Exactness gate:** Every timed arm (including every idealised bound) must produce byte-exact decoded output matching `bzip2 -dc` (verified by exact byte comparison and wrapping 64-bit word fold) AND pass every block's stored CRC-32.
- **Cold/actual delivery footprint rule:** For `Supplied` arms, all blocks' pre-built grammars are held concurrently in memory and traversed sequentially across all blocks per round (`431` blocks on `wikidata`: `73–480 MB` > host L3; on `w00` we additionally run an explicit 64 MiB LLC-eviction sweep between rounds), never re-timing a single hot block in L1/L2.
- **Metrics recorded per arm:** wall time (ms, median of 5 rounds on `w00` and 3 rounds on 431-block `wikidata` after 1 warmup round; labelled **VM 1T diagnostic**, 2-vCPU Xeon 2.30 GHz), stage breakdown (`setup`, `construct`, `emit_prep`, `emit`, `rle_crc_deliver`, `total`), exact footprint bytes (`grammar_core`, `aux_tables`, `pre_rle`, `plain_out`, `total_temp_written`), and operation counts (`wire_hops`, `rule_calls`, `port_visits`, `dependent_loads_per_visit`, `bytes_per_visit`).
- **Operation-elimination accounting:** Every finding explicitly names which operation, pass, or representation becomes unnecessary and distinguishes genuine **elimination** from **moving**, **deferring**, or **sharing** cost.

## Decision Rules & Stopping Conditions

1. **Headroom gate:** Report the exact ratio `BOUND_eval / Open_eval` and `S_direct / Open_eval` at both `t=0` and `t=16`.
   - If even an idealised bound at `t=16` cannot beat Open's evaluation-only time (or barely matches it), explicitly document WHY (e.g., identical `26.58M` port visits + larger delivery footprint) and state the exact structural change required (fewer visits or smaller per-visit footprint, not writer tuning).
   - If `BOUND_ordered_t16_phrases` or `BOUND_t16_fused2load_4lane` reveals substantial headroom over Open's evaluation, quantify the exact construction + ordering budget available to earn it.
2. **Hardware (i9) request gate:** Do NOT launch hardware or claim a production speedup from VM numbers. Identify whether there is a specific **discriminating i9 question** whose answer could reverse a structural conclusion (e.g., L2/L3 miss sensitivity between `t=16` fused 4-lane vs Open's 4-lane walk on the 256 KiB L2 / 20 MiB L3 i9-10900K), or conclude that no i9 run is justified yet.
3. **Deferral discipline:** Do not spend effort on span queue tuning, custom CRC fusion, or sparse-edit plumbing.
4. **Finite budget:** 1.5 active hours within the 2-hour hold (`expires 2026-12-12T10:35:17Z`, custody deadline `10:24:57Z`).
