# Breakthrough 10 GB/s Research — Four Angles & Ceiling Protocol

Investigation: `decoder-composition--ten-gbs-four-angles`
Base commit: `f49c30fa` (0.5.33 Qbase candidate merged at `c85b6d2c`)
Corpus: canonical `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), repeated ×4 (`838,800,784` output bytes, 1,724 blocks, 932 Open deferred-tour blocks).
Contract: whole-output `placed::contiguous::budget::attempt_budget` (exact path of `decode_parallel` on the target cell), fresh `demand_zero::try_zeroed` output buffer per round, byte-exact against `mibz2::decode_parallel`.

## Frozen Ceiling Gate (before building any candidate)

- Target: 10 GB/s on i9 Wikidata ×4 (~84 ms vs 145.6 ms = ~43% less total CPU work).
- **Stage ceiling rule:** Only pursue ideas whose measured whole-decoder oracle ceiling removes **>= 15% of total decoder CPU (`user_ms + sys_ms`)** on Wikidata ×4 (4 workers, primary; 1 worker diagnostic).
- Every exact oracle arm is verified byte-for-byte against `mibz2::decode_parallel`. Non-spelling floor arms (`O3a`, `O3b`) write deterministic bytes to measure the write+fault floor and are explicitly marked floor-only (not exact decode).
- When a candidate fails, record the measured cost that killed it and try one changed mechanism before moving on.
- Finish bar: either a byte-exact prototype with **>= 10% less whole-decoder CPU** on the VM (ready for i9 test), or a measured reason each angle cannot reach its ceiling.

## Phase 1 Oracle Arms (Whole-Decoder Ceiling Screen)

1. `BASE`: unmodified 0.5.33 Qbase (`attempt_budget`), byte-exact.
2. `O1_FREE_ALL_OPEN`: real scan + Huffman + MTF/RLE2 front; supply pre-recorded `(Program, tape)` for free (skips Pass 1, induction, wiring, interval_rle, chase_pages); real `Program::emit` (spelling + CRC + fresh destination write), byte-exact. Ceiling for Angle 1 (full intermediate-free construction straight to output tape).
3. `O1B_FREE_CONSTRUCT_KEEP_CHASE`: real scan + Huffman + MTF/RLE2 front; supply pre-recorded `(edges, inline16, lens, spelling, edited_len)` for free (skips Pass 1, induction, wiring, interval_rle); real `chase_pages` + real `Program::emit`, byte-exact. Ceiling for Angle 1 keeping the tour chase.
4. `O2A_FREE_CHASE_ONLY`: real scan + Huffman + MTF/RLE2 + Pass 1 + induction + wiring + interval_rle; skip `chase_pages` (supply pre-recorded tape for free); real `Program::emit`, byte-exact. Ceiling for removing the chase pass alone.
5. `O2B_PAIR_DOUBLE_Q1`: real scan + Huffman + MTF/RLE2 + Pass 1 + induction + wiring + interval_rle; substitute pre-doubled Q1 `edges` + dict (1 round, inline <=16B) for free, then run real `chase_pages` + real `Program::emit`, byte-exact. Ceiling for Angle 2 (pair doubling produced as a zero-cost by-product of construction).
6. `O2C_PAIR_DOUBLE_Q2`: same as `O2B` with 2 rounds of inline-capped doubling (up to 4 words merged <=16B), byte-exact.
7. `O3A_WRITE_FLOOR_ORD`: real plan (scan + Huffman + MTF + construct + capture); replace `Program::emit` with streaming ordinary-store `copy_from_slice` from a hot 64 KiB buffer into fresh `dst` (zero spelling compute, zero CRC compute; still pays fresh-page faults + zeroing + ordinary stores). Floor-only ceiling for Angle 3 with ordinary stores.
8. `O3B_WRITE_FLOOR_NT`: same as `O3A`, writing fresh `dst` with AVX2 `_mm256_stream_si256` non-temporal stores (+ `sfence`). Floor-only ceiling for Angle 3 with streaming stores on fresh pages.
9. `O3C_PREFAULT_BASE` / `O3D_PREFAULT_ORD` / `O3E_PREFAULT_NT`: diagnostic prefaulted-destination arms separating kernel page-zeroing/faults from store RFO + spelling + CRC on this KVM guest.
