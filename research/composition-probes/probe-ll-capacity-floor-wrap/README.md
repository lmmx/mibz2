# probe-ll-capacity-floor-wrap

Investigation `decoder-composition--probe-ll-capacity-floor-wrap` (7 December 2026). A safety audit, not a timing: nothing here is measured.

**Question.** #2720 saturated the `ll` capacity floor `max_len + 16` in the research `fused-scan-mtf` column flushes, because `ChunkSink::begin_block` is safe and takes any `max_len`, and the floor wraps for `max_len > usize::MAX - 16`. Its delta listed five composition-probe sites that repeat the pattern, reachability unaudited. Which of them let safe code write past an allocation?

## Verdict per site (at master 86147c8b + #2722)

| site | unsafe in reach? | reachable from safe code with a wrapping `max_len`? | disposition |
|---|---|---|---|
| `rle2-collapsed-huff-mtf-compose/src/u128_mtf.rs:178` (`ensure_ll_len`) | no: the module is `#![forbid(unsafe_code)]` | a wrap gives a short `ll` and a bounds-check panic, never a write past the allocation | unchanged |
| `blockpair-fused-open-scan/src/stream_fix.rs:126` (`bail_prefix_to_column`) | no: `#![forbid(unsafe_code)]`; it clears `ll` first, so the reserve is absolute | the raw writes happen in `V2MaximalSink`'s own flush, whose floor #2720 saturates | unchanged |
| `avx2-rle2-collapsed-huff-mtf-open/src/avx2_rle2_mtf.rs:276` (`ensure_ll_len`) | yes, behind the two ColumnDirect kernels | no: each kernel first `assert!`s `ll.len() >= max_len.saturating_add(16)` (release assert), so a wrapped, short `ll` panics before any raw write | unchanged (fails closed) |
| `avx2-rle2-collapsed-huff-mtf-open/src/zvu_mtf.rs:386` (`ensure_ll_len`) | yes, behind two ColumnDirect kernels | no: same saturated release `assert!` before each | unchanged (fails closed) |
| `direct-mtf-openlf-reverse-simd/src/direct_mtf.rs:475` (`flush_chunk_column_avx2`) | yes | **yes**: `DirectOpenLfSink::new`, `begin_block(.., usize::MAX, 1)` (routes to ColumnDirect because `max_len > 900_000`), one `flush_chunk` of a literal, 20 RUNB symbols and a literal | **repaired**: floor saturated |

## A second hole in the same probe

Reproducing the `direct_mtf.rs` overflow first crashed earlier, in this probe's own copy of `prescan_u8_avx2`: it used `_mm256_load_si256` on `&[u8; CHUNK_LEN]`, which carries 1-byte alignment, so a safe caller with an ordinary boxed chunk got SIGSEGV. That is incident 2026-12-06T224500Z-b5f53a's defect, which #2643 repaired in `fused-scan-mtf` but not in this vendored copy. Its safe entries (`DirectOpenLfSink` and `DirectSlot4Sink` `flush_chunk`) also did not enforce `len <= CHUNK_LEN - 64` or the patch contract. Repaired as #2643 did: unaligned loads, and both safe entries `assert!` `fused_scan_mtf::fused_mtf::chunk_entry_in_contract(len, patches)` before any unchecked code.

## Evidence

Regression tests, all safe code, in `direct_mtf.rs` (`mod column_capacity_floor`):

- `openlf_column_huge_max_len_never_writes_past_ll`: `max_len` in {MAX, MAX-1, MAX-15}, AVX2 and forced-scalar; a panic or an `ll` within its allocation passes.
- `openlf_misaligned_chunk_matches_aligned_and_contract_is_enforced`: a chunk at a non-32-aligned address decodes identically to the aligned copy on both paths; `len` of `CHUNK_LEN - 63` and `CHUNK_LEN`, a patch at `len`, a repeated patch and decreasing patches are all refused.
- `openlf_column_long_run_in_range_unchanged`: the in-range 2,097,152-row run decodes in full and identically on AVX2 and scalar.

Mutation controls (release build), each run against the repaired file with one repair reverted:

- floor back to `max_len + 16`: the test binary dies with SIGSEGV;
- prescan back to aligned loads: SIGSEGV in the misaligned test;
- entry assertion disabled: "len 4161 patches [] was not refused".

The crate's full `cargo test --release` (12 tests) passes; `cargo clippy --release --all-targets` is clean. Miri: see the delta.

## Not audited

- The probe's other raw-pointer flushes (`flush_chunk_openlf_avx2`, `flush_chunk_slot4_avx2`) were reached only through the now-asserted entry; their own output bounds were not re-proved here.
- `research/fused-scan-mtf/src/l2_fused.rs` (unsaturated floor at :964 and aligned prescan loads): its `ChunkSink` is a private adapter fed only by the decoder's aligned chunks with `max_len = 100_000 * level`, so no safe caller reaches either (the #2720 B5 review reached the same conclusion for the floor).
