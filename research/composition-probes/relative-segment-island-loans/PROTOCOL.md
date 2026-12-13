# Protocol: Relative-Destination Multi-Anchor Segment Loans (`decoder-composition--relative-segment-island-loans`)

Frozen before any timed measurement on pin `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`.

## Research question

PR #3053 / #3090 (`island-loans-i9`) demonstrated a low-traffic physical evaluation destination (44.18 ms preregistered P, 28.89 ms / 0.4515 GB DRAM exploratory C on i9-10900K for 838.8 MB Wikidata ×4) by avoiding the dense pre-RLE1 buffer and dense `unrle` pass, but its supplied 301 MB intermediate island programme required 2.88 s of dense acquisition for ×1.

Can we bypass the 301 MB intermediate island programme altogether by **constructively separating spelling, output extent, CRC-32, and final placement** directly inside paid multi-anchor BWT inversion (`OpenCells` 4-lane forward anchors + hybrid `Segmented`/`Column` for non-Open blocks)?

Specifically:
1. **Universal 5-State RLE1 Coalescence Lemma:** Every independent anchor segment `s > 0` with unknown incoming RLE1 state `(prev_in, run_in) in {0..255} x {0..4}` admits a finite clean-boundary prefix `P_s` (typically 2 raw bytes) after which all 5 equivalence classes of incoming states coalesce to stateless `(0, 0)` entry for `raw[t_s..]`. Thus 99.99%+ of each segment can be RLE1-expanded and CRC-32'd **in-walk while hot in L1d (4 KiB slabs)** without replaying any bytes after global order or prior extents are learned.
2. **In-Walk L1d-Hot Zero-Count Fast-Path + Streaming PCLMULQDQ CRC-32 + GF(2) `crc32_combine`:** During `Walk::run<4>` (preserving 4-lane MLP and 4 KiB L1d slabs unchanged), each flushed 4 KiB slab is checked in L1d for any `aaaa` quartet:
   - If zero quartets (~80%+ of slabs): hold back only the trailing 1..3 equal bytes, update segment CRC directly on the L1d-hot slab, and write the final post-RLE1 bytes ONCE into the segment's relative buffer (zero expansion copy, zero slab permute, zero backward tail shift, zero separate pre-RLE1 buffer, zero post-expansion CRC pass).
   - If >=1 quartet: expand the L1d-hot slab via sparse RLE1 into a tiny L1d-hot buffer, update segment CRC, and write the post-RLE1 bytes ONCE.
   - At block completion, propagate the true RLE1 state across the `<= 16` tiny prefixes `P_s`, settle exact block output length `N_out`, and verify the exact block CRC-32 via algebraic GF(2) `crc32_combine` in O(K log N) (~2 us) **before** any gather or consumer read.
3. **Constructive Separation of Placement (`S1A` vs `S1B` vs `S2`):** Compare zero-copy ordered slice-loan delivery (`S1A` flat chunk-list, `S1B` 16 front-padded contiguous relative segment buffers) against exact-extent single-pass contiguous gather (`S2`), shipped `Open+lanes+unrle+crc` (`B0`), an ablation without the zero-count fast-path (`S1B_NOFAST`), and the `island-loans-i9` reference (`I9_C`, separating acquisition vs evaluation).

## Exactness contract (mandatory gate; zero tolerance)

1. `#![forbid(unsafe_code)]` for all new modules (`coalesce.rs`, `crc_combine.rs`, `rel_lanes.rs`, `driver.rs`); SIMD calls only via existing `mibz2::rle` and `mibz2::crc` (or safe portable/existing AVX2 quartet check; if any new SIMD unsafe is ever added, B5 applies — we aim for zero new unsafe by checking safe autovectorized u64/SWAR or existing crate kernels first).
2. Exhaustive unit & adversarial tests (`test_exact.rs`):
   - 5-state coalescence exactness against scalar `mibz2::rle::unrle_scalar` across all 5 incoming equivalence classes and all binary/ternary strings up to length 8, plus targeted adversarial seams (`aaaa`, `aaaaa`, `aaaabbbb`, `count=0`, `count=255`, `RunUnfinished` at seam and at block EOF, non-coalescing all-`a` segments, empty/1-byte segments).
   - Algebraic GF(2) `crc32_combine` exactness against `mibz2::crc::crc32` across 10,000 random multi-segment splits (lengths 0..100,000).
   - Full `rel_lanes` differential verification against `plain` BWT + `rle::unrle` + `crc32` on periodic multi-cycle blocks, short blocks, and malformed `RunUnfinished` blocks.
3. Full pinned Wikidata corpus (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 decoded bytes; and ×4 = 1,724 blocks, 838,800,784 decoded bytes):
   - Byte-for-byte SHA-256 match against `bz2.decompress` (`e965d4...` / exact byte comparison for every block).
   - Exact per-block CRC-32 and per-stream combined CRC-32 match.
   - Exact wrapping little-endian u64 fold match (`2207528678264994632` on ×4, matching `island-loans-i9/main.rs`).

## Measured arms & complete acquisition-to-delivery cost ledger

All arms decode from the same pre-scanned `Symbols` (plus we separately record `scan` wall time so the full end-to-end compressed-bytes-to-folded-output ledger is complete) through MTF/Runs, inversion/construction, RLE1, CRC-32, combined CRC, and ordered reader `fold`:

- `B0`: Shipped `mibz2` (`OpenCells` with `lanes` permute+shift + `Segmented`/`Column` -> `rle::unrle` -> `crc32` -> ordered `Loan` fold).
- `S1A`: Joint Relative-Destination `ChunkList` Slice-Loan (4-lane walk + 5-state coalescence + L1d-hot zero-count/sparse RLE1 + L1d-hot CRC + `crc32_combine` -> ordered chunk-slice carry-fold; hybrid `Segmented`/`Column` for non-Open blocks).
- `S1B`: Joint Relative-Destination `PerSegContig` 16-Piece Loan (16 reusable front-padded relative segment buffers; prefix spliced in-place when `<= 16` B -> <=16 contiguous ~56 KiB slices -> ordered carry-fold).
- `S2`: Joint Relative-Destination `PerSegContig` + Exact-Extent Single-Pass Contiguous Gather (same as `S1B`, then single linear scatter into exact-sized contiguous `Vec<u8>` -> contiguous fold).
- `S1B_NOFAST`: Ablation of `S1B` without the L1d-hot zero-count fast-path (always runs `rle::unrle` on each 4 KiB slab into L1d scratch).
- `I9_C`: `island-loans-i9` reference arm `C` on the exact same machine and corpus, reporting BOTH full paid acquisition (`Lap` + `Tape` + `Cursor::classify` + `Cursor::attach`) AND supplied evaluator-only time.

## Pairing, budget, and decision rules

- Platform: local 2-vCPU Xeon VM (`Intel Xeon @ 2.30GHz`, AVX2, BMI2, PCLMULQDQ). No i9-10900K timing claims inferred from VM wall times.
- Paired rounds: 1 warm round + 7 shuffled paired rounds across all arms on Wikidata ×1 (431 blocks, 209.7 MB; 1 worker and 2 workers), plus isolated 233-Open-block sub-stage dissection and 1 full ×4 parity/ledger check (1,724 blocks, 838.8 MB).
- Record for every arm: median & IQR wall ms, sub-stage breakdown (MTF/Runs, Open construction, walk+in-walk RLE1/CRC, seam+combine, gather, dense unrle, dense CRC, reader fold), exact logical memory traffic (bytes written & read across every stage), peak worker scratch/loan working set, slab zero-count hit rate, and coalescence prefix length distribution.
- **Decision rule (exploratory VM screen):**
  - **PASS (constructive opportunity):** Exact parity on all tests and all 431×4 blocks, AND `S1B` (or `S1A`) achieves a paired median reduction of >= 15% on post-construction time (walk + RLE1 + CRC + delivery) AND >= 5% on full MTF-to-delivery paid time vs `B0` on the 233 Open blocks (and net reduction on full 431-block Wikidata), with quantified memory-traffic reduction >= 2.0× on post-walk passes.
  - **PARTIAL / NEGATIVE:** Record exact measured ledger and identify which obligations disappeared vs which remained (e.g., if `S1B` saves post-walk traffic cleanly while MTF+Open construction dominates total paid time, quantify the exact remaining fraction and whether `S2` gather erases `S1B`'s advantage).
- Finite compute budget: <= 15 minutes total compile + test + benchmark runtime; no workstation queue dispatch in this investigation.

---

## Appendix A: Recovery & Rescue Protocol (Frozen on `878be5afb773` before rescue implementation/timing)

Reconsidering premises after the #3173/#3183 swarms — specifically #3178 (`deferred-placement`, physical i9 **SUPPORTED** strict reversal: coarse cuts ~193 pieces/block make direct split delivery free to the reader at `W = 31.90 ms ≈ E = 31.75 ms` and `0.51 GB` IMC, while fine cuts ~9,000 pieces/block cost `184 ms`; #3178 explicitly left open *"Whether an issuer can produce coarse cuts cheaply during acquisition"*) — and after reproducing the full frozen baseline on `origin/master` (`878be5afb773`, `raw_run4_master_baseline.txt`):

### Diagnosis of frozen baseline (`raw_run4_master_baseline.txt`)
1. Exact parity confirmed across all 6 arms on all 431×1 blocks (Python `bz2.decompress` SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`) and 431×4 blocks (`fold = 2207528678264994632`).
2. `S1A` already ties/edges `B0` on 1W paid CPU (`0.9890x [0.9630, 1.0021]` all-431) and wins 2W wall (`475.16` vs `521.54 ms` x1; `1884.07` vs `2188.73 ms` x4), **but missed the original -15% post-construction / -5% full-decode PASS bar** for four identified mechanical reasons:
   - `find_first_quartet` (safe 3-compare loop) + `extend_from_slice` performs two full-slab scans where shipped AVX2 `mibz2::rle::unrle` already fuses quartet detection and copy into one 62-byte/iter pass (`21.11 ms` vs `~52 ms`).
   - `S1A_HOT` cleared `loan.flat_arena` before `construct_and_record`, triggering a spurious `900 KiB` `memset(0)` (`out.resize(n + INLINE, 0)` in `src/open.rs:602`) on every Open block.
   - `S1B` ratcheted 16 independent segment `Vec`s to `7,174 KiB` loan capacity (`4.1× B0`), polluting L2/L3 cache.
   - `S1A`'s `4 KiB` slabs emitted `243` slices/Open-block (just above #3178's `~193` coarse-cut regime) and doubled `CarryFold` time (`15.92` vs `8.01 ms`).

### Frozen rescue mechanisms (`#![forbid(unsafe_code)]`, zero new `unsafe`)
1. **4-Byte Clean-Cut Direct-`unrle` Lemma:** For any clean-entry slab `raw[..L]`, searching `cut` in `L-1..=L-4` (`cut >= 4`) for `raw[cut] != raw[cut-1] && !(raw[cut-4] == raw[cut-1] && raw[cut-3] == raw[cut-1] && raw[cut-2] == raw[cut-1])` proves `raw[..cut]` cannot end on `run == 4` and `raw[cut..]` begins in provably `RleState::CLEAN`. Thus shipped AVX2 `mibz2::rle::unrle(&raw[..cut], &mut loan.flat_arena, k)` expands directly from the L1d slab into `loan.flat_arena` in one pass, immediately followed by L1d-hot `crc::update_with`, with exact fallback to `process_clean_slab` when no cut exists in the last 4 bytes.
2. **Zero-`memset` Shared `loan.flat_arena` Reuse:** Keep `loan.flat_arena` initialized across blocks when passing it as `construct_and_record`'s scratch buffer, clearing it only immediately before `walk_rel` starts writing (eliminating both the `900 KiB` `outq_scratch` buffer and the per-block `900 KiB` `memset(0)`).
3. **Coarse-Cut Slabs + Adjacent-Chunk Merging (`SLAB ∈ {4 KiB, 8 KiB, 16 KiB}`):** Merge back-to-back chunks of the same segment in `flat_arena` (`prev_start + prev_len == start`) and sweep `SLAB = 4 KiB` (`S1C_4K`), `8 KiB` (`S1C_8K`, ~120 slices/Open-block — strictly below #3178's 193-piece free-reader threshold), and `16 KiB` (`S1C_16K`, ~60 slices/Open-block), plus `S1C_8K_GATHER` (exact-extent contiguous gather control mirroring #3178 `W` vs `J`).

### Frozen rescue decision rules
- **Mandatory exactness gate:** Exhaustive verification of `find_clean_tail_cut` + `process_clean_slab_direct` across all ternary strings `n <= 8` and adversarial streams, plus 100% byte-for-byte & CRC parity on all 431×1 and 431×4 Wikidata blocks.
- **Paired benchmark:** 1 warm + 7 shuffled paired rounds on `wikidata.bz2` (1W thread-CPU via `/proc/thread-self/schedstat`, 1W wall, 2W ordered-loan wall) + clean isolated post-construction 7-round paired thread-CPU on the 233 Open blocks (without per-block `/proc` syscall overhead).
- **PASS (strong paid capability & i9 transfer candidate):** Best `S1C_*` beats `B0` by `>= 5%` on paired 1W full MTF-to-delivery CPU (`all_1w_cpu` median ratio `<= 0.95`, IQR upper `< 0.98`) AND `>= 15%` on isolated 233-Open-block post-construction CPU (`<= 0.85x`), with mean `<= 193` slices/Open-block, peak loan `<= 2.0 MiB`, and peak worker scratch `<= 1.0 MiB`.
- **PARTIAL (useful paid capability / scoped ceiling):** Beats `B0` cleanly on post-construction CPU (`< 0.95x`, IQR upper `< 0.98`) and/or 1W/2W full decode (`< 1.00x`) with coarse `<= 193` slices/block and reduced memory/scratch traffic, while quantifying the exact remaining MTF+Open construction ceiling.
- **NEGATIVE / STOP:** Fails to beat `B0` on paired post-construction CPU (`>= 1.00x`) or full 1W paid CPU (`>= 1.00x`).
- No workstation queue dispatch in this investigation; if PASS or strong PARTIAL on post-construction + 2W lending, hand off an explicit bounded physical i9 comparison candidate without queuing unreviewed runs.

