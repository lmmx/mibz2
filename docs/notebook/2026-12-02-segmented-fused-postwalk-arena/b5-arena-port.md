# B5 addendum: porting the fused post-walk onto the chunk arena (implementer's statement)

*2 December 2026, head `dfe30d8e` on `build/sfp-rebase-2341` (parent `f6058aa9`, #1311's diff rebased as `36539bf2`, on master `6a73ae96`). This amends `../2026-12-02-segmented-fused-postwalk-reprice/b5-safety-argument.md` (sites U1–U8) for the port only. It is the implementer's argument, not the independent review. Reviewer's involvement: I wrote this port; I did not write #1311's kernels or #2341's arena.*

## Why a port was needed

#2341 replaced `SegScratch::bufs: Vec<Vec<u8>>` (one buffer per segment) with one flat arena of `SEG_CHUNK` = 512-byte chunks, per-segment `SegMeta { head, tail, len }` and a doubly-linked `ChunkLink { next, prev }` table. The fused kernels read `bufs[seg]` from its end backwards. `36539bf2` therefore no longer compiled on master.

## What changed

- **`SegScratch::rev_chunks(seg, limit)` and `RevChunks`** (new, safe): yields `(offset, &arena[base..base + take])` for the segment's bytes `[0, min(len, limit))`, from the tail chunk down via `links[c].prev`. Every slice is a bounds-checked index into `arena`, every link read a bounds-checked index into `links`. Termination does not depend on the links: `hi` strictly decreases by the slice length (at least 1) on each step, and iteration stops at `hi == 0`, so at most `ceil(hi / SEG_CHUNK)` slices are produced. A malformed link (`NO_CHUNK` or out of range) panics in safe indexing; it is never dereferenced unchecked.
- **U4 (AVX2 kernel)** no longer has `bufs.get_unchecked`. For each slice `b`, the existing inner loop runs unchanged with `pos` starting at `b.len()`: `chunk = pos.min(BUF_CAP − buf_len)`, `pos −= chunk`, source `b[pos..pos + chunk]`, destination `rev_buf[buf_len..buf_len + chunk]`. So `pos + chunk ≤ b.len()` and `buf_len + chunk ≤ BUF_CAP` hold as before, with `b` a slice of `self.arena` and `rev_buf` a stack array (disjoint). The 32-byte AVX2 loop and the `reverse_copy_scalar` remainder are unchanged.
- **U8 (scalar kernel)**: same change, same ranges.
- **The bytes-remaining count** passed to `decode_rev_buf_avx2!` (`rem_after`, used for `grow_out`'s sizing and EOF) and the scalar EOF test now include the slice's offset: `rem_after = rem_n + lo + pos`, `is_eof = rem_n == 0 && lo + pos == 0`. Within a segment, the bytes still to stream are the current slice's first `pos` bytes plus every lower offset, i.e. `lo + pos`. This is a correctness quantity (EOF and the growth hint), not a memory-safety one: `grow_out` re-establishes the store invariant from `need` regardless of the hint (U5, U6 unchanged).
- **U3 (short-cycle copy)** is now safe code: `reverse_segment_into` writes each slice reversed into `dst[at..at + len]` through a checked sub-slice. The earlier argument's dependence on `off == m` (point 2 for the reviewer) is now enforced by bounds checks: a mismatch panics instead of overrunning `cyc`.
- **The chain loop** reads `self.segs[seg].len` (checked) where it read `self.bufs[seg].len()`.

The `unsafe` sites after the port: U1, U2, U4 (the AVX2 reverse within one checked slice), U5, U6, U7 and U8 (`reverse_copy_scalar` within one checked slice). U3 and U4's unchecked index are gone.

## What the port relies on from #2341

`segs[seg].tail` is the segment's last non-empty chunk, and `prev` links lead from it back to `head` through exactly `ceil(len / SEG_CHUNK)` chunks, every chunk but the tail full. Master's `check_segments` test (used by every room-walk variant's tests) asserts exactly this for each walk, including `for_each_chunk_rev` reproducing the segment's bytes and the chain ending at the recorded tail, and #2341's B5 review argued the `finish` unlink that keeps it so. If it failed, the effect would be wrong bytes or a safe panic, never an out-of-bounds access, because every read goes through the checked slices above; byte parity (below) would catch wrong bytes.

## Evidence on this head

- `cargo test --release`: 312 passed, 0 failed. `cargo clippy --all-targets -- -D warnings`, default and `trace,moonshot,ideal-parts`: clean. `cargo fmt --check`: clean.
- The fused parity fixture (`miri_fused_postwalk_edges_and_parity`) now builds real chunk chains with `alloc_chunk`/`push_byte` (splits up to 4097 bytes give exactly-full, one-over and partial tails), plus two new short-cycle cases whose segments span several chunks (a 1537-byte cycle on the stack buffer, a 5000-byte cycle on the heap buffer). Both the scalar and the detected AVX2 kernels are checked against `assemble_reversed_with` + `rle::unrle` + `crc32`.
- Miri (nightly 2026-12-01): `bwt::tests::miri_*`, 5/5, no UB (includes the fused fixture and the room-walk handoffs).
- Parity with libbzip2 through `examples/ab.rs` on the six `ab gen DIR 4` corpora at 1, 2 and 4 threads: 18/18 output hashes equal.
- Fuzz-smoke as `test.yml` runs it (fuzz profile, 30 s each): classic seed 1, pipeline, service, cells seed 42, teams: no failure written.

Not run here: Wikidata parity cells (the corpus is not on this machine), mutation testing, and the independent adversarial review, which remains required before merge.
